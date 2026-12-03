# Guía de uso

Sampler de breaks con live coding en la terminal: cortas un break (el amen,
por ejemplo) en sus golpes, los secuencias con una mini-notación y lo
controlas todo desde un script de Lua que se recarga en caliente.

Todos los bloques de código Lua de esta guía se comprueban en los tests
(`cargo test -p script --test guide`): se cargan contra el break sintético
y deben funcionar sin errores. Las recetas están también como archivos en
`scripts/ejemplos/`.

**¿Nunca has usado el programa?** Empieza por el tutorial, [Tu primera
canción, de principio a fin](PRIMERA-CANCION.md): un paso a paso que monta
una canción entera, con enlaces a esta guía en cada paso (y de esta guía
al paso que la usa). Esta es la guía de referencia.

## Índice

- [Qué se puede hacer](#qué-se-puede-hacer)
- [1. Inicio rápido](#1-inicio-rápido)
- [2. Atajos de teclado](#2-atajos-de-teclado)
- [3. Mini-notación](#3-mini-notación)
- [4. API de Lua](#4-api-de-lua)
- [5. Cuantización, recarga atómica y errores](#5-cuantización-recarga-atómica-y-errores)
- [6. Recetas para amen breaks](#6-recetas-para-amen-breaks)
- [7. Solución de problemas](#7-solución-de-problemas)
- [Tutorial: Tu primera canción, de principio a fin](PRIMERA-CANCION.md) (otro archivo)

## Qué se puede hacer

Un mapa de todo, con dónde se explica. Las funciones de Lua están todas en
la sección 4 (con sus parámetros, rangos y un ejemplo cada una).

**Cortar el sample**
- Cortar por transitorios (`sample:slice(n)`) o en partes iguales
  (`slice_grid(n)`), y detectar el tempo del break (`detect_bpm`, o
  «Detectar el BPM del sample» en la paleta).
- Prepararlo al importar: recortar silencios, normalizar y fundidos
  (`sample(ruta, { trim, normalize, fade_in, fade_out })`), y estirarlo al
  tempo de la canción sin cambiar el tono (`sample:stretch()`).
- Etiquetar cortes (`cortes:name`, o desde la interfaz), moverlos y
  redimensionarlos a oído, cada uno con su inicio y su final aunque queden
  huecos o solapes (arrastrando en la onda, `,` `.` en el modo tocar, o
  `cortes:move`; se escribe en el código como `slice({ {inicio, fin}, ...
  })` y se guarda con Ctrl-S), crearlos y quitarlos (`n` y
  Supr, o con el clic derecho en la onda), con zoom en la vista del sample
  para afinar (`+` `-`, la rueda del ratón), y llevar cada inicio al cruce
  por cero más cercano para que no haga clic (`slice(n, { zero_cross = 2 })`).
- Saber qué nota toca cada corte de una melodía, en cifrado americano
  (`C#4`): la vista del sample la escribe en cada marca, «Notas de los
  cortes» en la paleta las lista y `cortes:note(i)` la da en Lua. Y la
  tonalidad de un sample entero («Tonalidad del sample» en la paleta, o
  Ctrl-K en el explorador), para ponerla de raíz del instrumento o de
  tonalidad de la canción.
- Dar forma a cada corte (`cortes:set`: ataque, cola, pan, la parte que
  suena, bucle sin clic en el salto o ida y vuelta) y ponerle sus propios efectos
  (`cortes:fx`: ensuciar solo la caja, bajar solo el bombo).
- Editar un corte sin copiar su audio: otra duración (`dur`, recortado,
  estirado sin cambiar el tono o sostenido en bucle), tocarlo a varias
  notas (`cortes:instrument(i)`, con la raíz de su tono) y deformarlo
  (`bend`, `rev`, `warp`, `smear`, `formant`); ver
  [Editar un corte](#editar-un-corte-duraciones-notas-y-deformaciones).
- Lanes de automatización: una curva de puntos con su propia duración en
  cualquier parámetro que admita curvas (`pista:auto`), que se ve, se
  dibuja con el ratón y se graba tocando un mando; ver
  [Automatizar con lanes](#automatizar-con-lanes).
- Ver lo que suena, al estilo de Strudel: `pista:punchcard()` y
  `pista:pianoroll()` (del patrón, con el cursor), `pista:scope()` y
  `pista:spectrum()` (del audio de la pista), y lo mismo del master con
  `master():spectrum()`; `viz_off()` las quita; ver
  [Ver lo que suena](#ver-lo-que-suena).

**Secuenciar** (sección 3 y sección 4)
- Pasos con la mini-notación: reverse, pitch con duración (`^`) o sin ella
  (`%`), volumen, retrigger, corte del filtro por paso (`~`), notas largas
  (`_`) y acordes.
- Longitud por pista (polirritmos), `every`, `chance`, `fill`, swing y
  humanize, generadores (`euclid`, `rotate`, `mutate`, `shuffle`,
  `reverse_pattern`), escalas y `melody`, y la tonalidad de la canción
  (`key`, con grados en `melody`) y transponerlo todo (`transpose`).
- Modos gate y one-shot y grupos de choke (`pista:mode`, `pista:choke`).
- Ver y editar melodías, bajos y patrones de cortes en un piano roll
  («Piano roll» en la paleta, o en su ventana con `--window-roll`): cada
  cambio se escribe en su token del código.

**Sonido**
- Efectos de pista (`pista:fx`): filtros, bitcrusher, compresor,
  distorsión, volumen (`gain`), EQ de 4 bandas y EQ dinámico con
  sidechain, y de modulación: flanger, phaser y chorus (ver
  [Barridos](#barridos-flanger-phaser-y-chorus)); y los mismos por corte
  (`cortes:fx`), salvo el flanger y el chorus.
- Moverlos en el tiempo con `ramp()` y `lfo()`, o por paso con `~`.
- Macros (`macro`): un control de 0 a 1 que mueve a la vez varios
  parámetros de varias pistas, en vivo desde la paleta («Macros») o con
  un control MIDI; y MIDI learn: un mando de tu controlador para cada
  parámetro («MIDI learn», sin tocar el script).
- Delay y reverb como envíos (`bus`, `pista:send`).
- Grupos de pistas (`group`): se suman y pasan juntas por sus efectos (un
  compresor que pega la batería), su volumen, su pan y sus envíos.
- Instrumentos con polifonía y ADSR (`sample:instrument`), transponer sin
  cambiar la duración (`%`, `keep`), conservar los formantes o moverlos
  sin cambiar la nota (`pista:formant`, `formant` en un corte o un paso).
- Sintetizadores sin sample (`synth`): el bajo ácido del 303
  (`synth("acid", {...})`) y un subgrave limpio (`synth("sub", {...})`),
  con accent (`!`) y slide (`/`) por paso, y en cualquiera de ellos un sub
  dividido de su oscilador (`sub`, `sub_div`...; también por paso:
  `{sub=0.5,sub_div=3}`).
- `subharm{...}`, inspirado en el Subharmonicon: seis capas que dividen la
  frecuencia de la nota (`div`) y el compás (`rdiv`), para poliritmos de
  subarmónicos.
- `sh101{...}`, un monosynth de bajo y lead como el SH-101: sierra y pulso,
  sub, ruido, un ladder que autooscila, una sola envolvente, LFO,
  portamento y legato con prioridad a la última nota.
- `fm{...}`, síntesis FM: senos que se modulan la fase unos a otros, para
  campanas, piano eléctrico, bajos metálicos y percusión metálica;
  polifónico, con sonidos de partida.
- `arp(notas, {...})`, un arpegiador que convierte un acorde en un patrón
  de `melody` al cargar, siempre igual: diez modos, octavas, figura,
  gate o legato, swing, acentos y silencios.
- `kick{...}`, un bombo sintetizado: un seno con barrido de pitch, click,
  saturación sin aliasing audible y paso bajo; mono, cada golpe igual que
  el anterior y sin clics al cortarlo, con cuatro sonidos de partida.
- `snare{...}`, `hat{...}`, `clap{...}` y `tom{...}`, percusión sintética
  para breakcore e IDM: caja con caída de pitch y chasquido, charles
  metálico o de ruido con abierto y cerrado que se cortan, palmas y tom;
  cada golpe igual o con `variacion` determinista, y redobles con rampa
  por paso (`xr8{vol=0.3..1,pitch=0..7}`).
- Texturas con granos y congelar un instante (`pista:grains`,
  `pista:freeze`).
- Ver dónde se pisan las pistas en frecuencia y que el EQ sugerido se
  escriba solo («Choques de frecuencia», `priority`), y cuánto baja cada
  EQ dinámico y compresor mientras suena («Vista del sidechain»).
- Congelar una pista terminada para ahorrar CPU («Congelar la pista
  seleccionada»; `frozen` en el script, reversible).

**Estructura**
- Secciones y línea de tiempo (`section`, `arrange`), saltar y repetir
  secciones en vivo, variantes A/B (`variant`), rampas de tempo y otros
  compases (`bpm_ramp`, `meter`).
- Historial de versiones del script («Versiones» en la paleta).

**Tocar en vivo** («Modo tocar», «MIDI»)
- Disparar cortes y notas con el teclado o por MIDI, preescuchar, mute y
  solo al instante, tap tempo, metrónomo.
- Grabar lo tocado como `steps("...")`, seguir el tempo de un reloj MIDI
  y mandar las notas por MIDI a un synth (`pista:midi`).

**Editor** (sección 2)
- Autocompletado, ayuda contextual y errores subrayados mientras escribes;
  el código coloreado según una paleta, también la notación dentro de las
  cadenas ([Resaltado de sintaxis](#resaltado-de-sintaxis));
  paleta de comandos (F1) y línea de órdenes (F2); biblioteca de bloques y
  ranuras; el editor en su propia ventana (`--split`); dónde sirve el
  ratón, en [El ratón, de un vistazo](#el-ratón-de-un-vistazo).

**Sacarlo** («Renderizar a WAV», «Proyectos»)
- Exportar la mezcla a WAV, remuestrear una pista para volver a cortarla y
  guardar proyectos `.sampler` (script, carpeta de samples, tempo,
  etiquetas y ajustes de corte).

Los cambios del script entran siempre al empezar el compás siguiente y, si
algo está mal, sigue sonando lo anterior (sección 5).

## 1. Inicio rápido

### Generar el break sintético

El repositorio no trae samples con derechos. Para probar hay un break
sintético (bombo, charles y caja, 8 golpes):

```sh
scripts/render-demo.sh
```

Genera `renders/synth_break.wav` y, de paso, renderiza una demo en
`renders/demo.wav`. Si solo quieres el break:

```sh
cargo run -p engine --example synth_break -- renders/synth_break.wav
```

Sus 8 cortes son: 1 bombo, 2 charles, 3 caja, 4 charles, 5 bombo, 6 bombo,
7 caja, 8 charles. Las recetas de esta guía usan esa numeración; con un
amen de verdad los golpes caen en otros números (mira la vista del sample o
la lista de cortes que imprime `--render`).

> **Usado en el tutorial:** [paso 1, Preparar la carpeta](PRIMERA-CANCION.md#paso-1-preparar-la-carpeta).

### Saber el tempo del break

```sh
cargo run -p tui -- renders/synth_break.wav --detect-bpm
```

Propone el `bpm()` y cuántos compases dura el sample, suponiendo que es un
loop de compases enteros (lo normal en un break preparado para samplear).
Si dos tempos encajan igual (un break en corcheas vale a 86 y a 172), da
el más cercano a 130 y menciona el otro. En la interfaz, «Detectar el BPM
del sample» (paleta) hace lo mismo con el sample de la pista seleccionada
y deja escrita la orden `bpm 140`: Enter cambia (o añade) la línea `bpm()`
del script, sin guardar. En Lua, `sample(...):detect_bpm()`.

Si prefieres marcarlo tú, «Tap tempo» (paleta) cuenta golpes: pulsa
espacio al pulso (cuenta la media de los últimos 8; una pausa de más de
2 s empieza otra cuenta) y Enter pone `bpm(N)` en el script; Esc cancela.
Para que el tempo cambie a lo largo de la canción, `bpm_ramp(desde,
hasta, "8 compases")`, y para otro compás, `meter(3, 4)` o `meter(7, 8)`
(sección 4).

Para elegir un WAV sin salir de la interfaz, «Explorador de samples»
(paleta) lista los de la carpeta de muestras y sus subcarpetas: escribe
para filtrar por nombre, ↑ ↓ eligen y preescuchan cada uno en la voz
aparte (sin tocar las pistas), Tab lo vuelve a sonar, Enter escribe
`sample("ruta")` en el cursor, Ctrl-K analiza su tonalidad (abajo) y Esc
cierra.

Para tocar el break **a otro tempo sin cambiar su tono**, estíralo:
`sample("amen.wav"):stretch(140):slice(8)` lo pasa de 140 al tempo de la
canción (sin el número, usa el que detecta). Cada golpe cae en la rejilla
nueva y la vista del sample lo dice (`140→170 BPM`); los ajustes de cortes
siguen en ms del sample original. Ver `sample:stretch` en la sección 4.

> **Usado en el tutorial:** [paso 3, Cargar un break y trocearlo](PRIMERA-CANCION.md#paso-3-cargar-un-break-y-trocearlo).

### Saber la tonalidad de un sample

«Tonalidad del sample» (paleta) analiza el sample de la pista
seleccionada, y Ctrl-K en el explorador, el que tengas elegido. El
análisis va aparte (el audio no se entera) y tarda poco; mientras, el panel
dice «analizando…». Enseña:

- **Las tres tonalidades más probables** («A menor», «C mayor»...), cada
  una con una barra de cuánto encaja (de 0 a 1). ↑ ↓ eligen una.
- **La raíz propuesta**: la tónica en la octava donde más suena (`A3`).
- **La confianza** (de 0 a 1) y, por debajo de 0,5, el aviso «confianza
  baja»: material percusivo (un break), ruido o una sola nota (con una
  nota no se sabe si es mayor o menor: las dos salen casi empatadas).
- **La tonalidad de la canción**, si el script tiene `key()`.

Y tres acciones, que solo escriben en el editor (nada se carga hasta
Ctrl-S, y Ctrl-Z lo deshace de una vez):

- `r`: **usar como raíz del instrumento**: pone `root = "A3"` en el
  `instrument()` de ese sample (en `sample("x.wav"):instrument(...)` o en
  `local s = sample("x.wav")` y `s:instrument(...)`), cambiando la raíz que
  hubiera o añadiéndola.
- `i`: **insertar** `sample("x.wav"):instrument({ root = "A3" })` en el
  cursor.
- `k`: **proponer como tonalidad de la canción**: escribe
  `key("A", "minor")` (sustituye la línea `key()` que haya, o va detrás de
  `bpm()`). Nunca se aplica sola: la ves en el código y la cargas tú.

Cómo lo calcula: un cromagrama (cuánto suena cada nota de C a B, con los
picos del espectro de C2 a C8) comparado con los perfiles de tonalidad
mayor y menor de Krumhansl, en las 24 tonalidades. Va bien con material
tonal (acordes, una melodía, un pad); con un break o un golpe, el aviso.

**Si sale mal**: un loop con mucho bajo en la quinta puede dar la
tonalidad de la quinta (E menor en vez de A menor): mira la segunda y
la tercera, y elige con ↑ ↓ antes de `r`, `i` o `k`. Si dice «no encuentro
el instrument()», el script crea el instrumento de otra forma (una
función, una tabla): usa `i` y cópialo donde toque. «nada que analizar»
es silencio o un sample de menos de una décima de segundo.

### Usar un sample propio

Se leen WAV, FLAC, MP3, OGG y AIFF (cualquier frecuencia; se resamplean
al cargar). `sample("archivo.wav")` busca el archivo, en este orden:

1. en la carpeta de samples de `samples =` del proyecto (o la orden
   `muestras`), si la hay; si no, junto al script;
2. junto al script (si la de antes era otra);
3. en `samples/` junto al script (la carpeta de samples del proyecto);
4. en la carpeta global de `[samples] carpeta` (`config.toml`).

Gana la primera que lo tenga, así que un script de antes carga los mismos
samples que antes. Si otra carpeta de después tiene **otro** archivo con
el mismo nombre, sale un aviso (el nombre es ambiguo). Si no está en
ninguna, sale un aviso con dónde se buscó y esa pista **suena en
silencio** (diez segundos de silencio, con los cortes que pida
`slice(n)`): lo demás sigue sonando. Un archivo que está pero no se puede
leer (roto) es un error, y sigue sonando lo anterior. Pon el WAV junto al
`.lua` o en `samples/`, o añádelo desde el explorador (ver «Añadir samples
al proyecto»):

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

o crea un proyecto que diga dónde están los samples (ver más abajo).

Si el WAV trae silencio delante o detrás, está bajo de nivel o acaba con
un chasquido, prepáralo al importarlo:
`sample("amen.wav", { trim = true, normalize = true, fade_out = 10 })`
recorta el silencio de los extremos, lleva el pico a 0 dB y pone un
fundido de salida de 10 ms (ver `sample` en la sección 4). El archivo no
se toca: se prepara al cargar y se guarda para la carga siguiente.

Recuerda respetar los derechos de los samples si publicas lo que hagas.

> **Usado en el tutorial:** [paso 1, Preparar la carpeta](PRIMERA-CANCION.md#paso-1-preparar-la-carpeta).

### Abrir la interfaz

```sh
cargo run -p tui -- --edit mi-cancion.lua --new
```

Con `--new`, si el script no existe se abre una plantilla (el archivo se
crea al guardar, en una carpeta que ya tiene que existir); si existe, se
abre tal cual. Sin `--new`, una ruta que no existe es un error que dice
dónde se ha buscado (así una errata en el nombre no abre en silencio un
script vacío):

```text
error: mi-canción.lua: el script no existe (buscado en /home/yo/sampler/mi-canción.lua); para empezar uno nuevo con la plantilla: tui --edit mi-canción.lua --new
```

Un proyecto (`.sampler`) que no existe es siempre un error: se crea desde
la interfaz con la orden `guardar`. A la izquierda está el
explorador de archivos (desde 120 columnas); en el centro, arriba, la
forma de onda del sample, el tracker y el mezclador, y pestañas con los
efectos y lo demás; abajo, el editor; arriba
del todo, los menús y la cabecera con el transporte y el master (ver «La
pantalla: tamaños, pestañas, foco y menús», más abajo). Ctrl-S guarda y carga. El tracker
enseña sus 16 pasos enteros en cuanto caben; en una terminal más baja se
desplaza siguiendo el paso que suena.

**Sin `--allow-audio` no suena nada**: el motor avanza igual (el tracker se
mueve), pero el audio se tira. Para oírlo por la tarjeta:

```sh
cargo run -p tui -- --edit mi-cancion.lua --new --allow-audio
```

> **Usado en el tutorial:** [paso 2, Abrir un proyecto nuevo](PRIMERA-CANCION.md#paso-2-abrir-un-proyecto-nuevo).

### La pantalla: tamaños, pestañas, foco y menús

La ventana se reparte según el tamaño de la terminal, y cambia en vivo al
cambiarlo (el audio no se entera). Arriba van siempre la **cabecera**
(marcha o paro, BPM, compás y paso, el cue, la variante, lo que se graba,
el error y los avisos del código, y a la derecha el master con
`LIMITADOR` o `SATURA`) y la **regla**: una línea que crece de izquierda
a derecha a lo largo del compás que se oye (con el compás de la canción:
en 3/4 o 7/8 también llega al final con el compás) y vuelve a empezar en
el siguiente, con la línea de tiempo de las secciones detrás. Parada, la
línea queda vacía; grabando, lo lleno va en el color de error. Sus
colores, `regla` y `regla_vacia` en `[colores]`; con
`[interfaz] regla_marcas = "tiempos"` (o `"pasos"`) lleva una muesca por
tiempo, y `regla_subcelda` elige cómo crece la celda del frente (ver
[la configuración](#configuración-teclas-y-colores)). Abajo, el mensaje
y las **teclas del panel con el foco** (`EDITOR`, `TOCAR`, `MEZCLA`, `ARCHIVOS`...). En medio:

- **A la izquierda, el explorador de archivos** (`0 archivos`), desde 120
  columnas. Con menos no se ve y Alt-E lo abre encima (ver [El explorador
  de archivos](#el-explorador-de-archivos)).
- **Abajo, el editor**, a todo el ancho que deja el explorador; su alto se
  cambia arrastrando su borde de arriba o con Ctrl-Alt-↑↓, Alt-Z lo
  maximiza y Alt-W lo hace flotar (ver [El editor abajo, maximizado o
  flotante](#el-editor-abajo-maximizado-o-flotante)).
- **Arriba, el sonido**, según el tamaño:
  - **Pequeña** (menos de 100×30): la forma de onda en pocas filas y
    debajo **pestañas** con todo lo demás (el tracker, el mezclador, los
    efectos, las lanes y las vistas que se abran). Los menús no tienen
    fila: F10 los enseña encima de la cabecera.
  - **Mediana**: arriba la barra de menús; la forma de onda, el tracker
    con el mezclador al lado y, debajo, las pestañas (efectos, lanes y las
    vistas que se abran) a todo el ancho.
  - **Ancha** (desde 160×45): la onda, el tracker y las pestañas, y una
    columna a la derecha con el mezclador y la **referencia** de teclas
    del foco.
  - Si el editor crece y al sonido le queda poco alto, se coloca como en
    el tamaño de abajo.
- **Diminuta** (menos de 40×10): una línea dice que la terminal es
  demasiado pequeña y que el audio sigue; las teclas siguen funcionando.

Al achicar la terminal se quita, por orden: el explorador (por debajo de
120 columnas), el tracker y el
mezclador (a las pestañas), la barra de menús, la regla y el mensaje, y
por último todo menos la línea mínima.

A 80×24:

```text
▶ en marcha   120.0 BPM   compás 0   paso 05
━━━━━━━━━━━━━━━━━━━━━━━━━━━╾────────────────────────────────────────────────────
┌ sample · drums · break.wav · 0.12 s · 2 cortes · corte 1 0.0 ms ─────────────┐
│1⣤⣤⣤⣤⣤⣤⣤⣤⣤⣄⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀2⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀│
│⡇                                      ⡇                                      │
└──────────────────────────────────────────────────────────────────────────────┘
 3 tracker   4 mezcla   5 efectos   6 lanes   8 espectro   7 scope
┌ tracker · compás 0 · drums ▶01 · 2 cortes · ciclo 1 · pista 1 ───────────────┐
│   drums           kick                                                       │
│03 ---             ---                                                        │
│04 01              01                                                         │
│05 ---             ---                                                        │
│06 02              ---                                                        │
└ ▲3 ▼9 ───────────────────────────────────────────────────────────────────────┘
┌ song.lua ────────────────────────────────────────────────────────────────────┐
│ 1 bpm(120)                                                                   │
│ 2 local amen = sample("break.wav"):slice(2)                                  │
│ 3 track("drums", amen):steps("1 . 2 .  1 . 2 .  1 . 2 .  1 . 2 .")           │
│ 4 track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")│
│                                                                              │
│ⓘ bpm(n)  Tempo en pulsos por minuto, de 20 a 400.                            │
└──────────────────────────────────────────────────────────────────────────────┘
cargado: entra en el siguiente compás
EDITOR  Ctrl-S guardar y cargar · Ctrl-L cargar · Ctrl-Espacio marcha/paro · Ctr
```

A 120×40:

```text
 Archivo   Editar   Pista   Transporte   Ver   Ventanas   Ayuda                                    F10 menú · F1 paleta
▶ en marcha   120.0 BPM   compás 0   paso 05                                     master    ████████  +0.0 dB  LIMITADOR
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━───────────────────────────────────────────────────────────────────────────────
┌ 0 archivos ────────────┐┌ sample · drums · break.wav · 0.12 s · 2 cortes · corte 1 0.0 ms ───────────────────────────┐
│ ▾ tui_pantalla_tamanos ││1                                             2                                             │
│   ♪ break.wav          ││⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣇⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣧⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣄⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀│
│   λ song.lua ◂         ││⡇                                             ⡇                                             │
│                        ││⡇                                             ⡇                                             │
│                        │└────────────────────────────────────────────────────────────────────────────────────────────┘
│                        │┌ tracker · compás 0 · drums ▶01 · 2 cortes · ciclo 1 · pista 1 ┐┌ mezclador ────────────────┐
│                        ││   drums           kick                                        ││drums    kick     master   │
│                        ││01 ---             ---                                         ││··       ··       ██       │
│                        ││02 02              ---                                         ││··       ··       ██       │
│                        ││03 ---             ---                                         ││██       ██       ██       │
│                        ││04 01              01                                          ││██       ██       ██       │
│                        ││05 ---             ---                                         ││-6.0     -6.0     +0.0     │
│                        ││06 02              ---                                         ││vol 1.00 vol 1.00          │
│                        ││07 ---             ---                                         ││M S      M S      LIM      │
│                        ││08 01              01                                          ││                           │
│                        │└ ▲1 ▼7 ────────────────────────────────────────────────────────┘└───────────────────────────┘
│                        │ 5 efectos   6 lanes   7 scope                           ┌ 8 espectro ───────────────────────┐
│                        │┌ efectos por pista ────────────────────────────────────┐│esperando audio del master (suena a│
│                        ││drums                       kick                       ││                                   │
│                        ││vol 1.00 ██░░░░░░           vol 1.00 ██░░░░░░          ││                                   │
│                        ││nivel ██████░░░░░░          nivel ██████░░░░░░         ││                                   │
│                        ││sin efectos                 sin efectos                ││                                   │
│                        │└───────────────────────────────────────────────────────┘└───────────────────────────────────┘
│                        │┌ song.lua ──────────────────────────────────────────────────────────────────────────────────┐
│                        ││ 1 bpm(120)                                                                                 │
│                        ││ 2 local amen = sample("break.wav"):slice(2)                                                │
│                        ││ 3 track("drums", amen):steps("1 . 2 .  1 . 2 .  1 . 2 .  1 . 2 .")                         │
│                        ││ 4 track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")              │
│                        ││                                                                                            │
│                        ││                                                                                            │
│                        ││                                                                                            │
│                        ││                                                                                            │
│                        ││ⓘ bpm(n)  Tempo en pulsos por minuto, de 20 a 400.                                          │
└────────────────────────┘└────────────────────────────────────────────────────────────────────────────────────────────┘
cargado: entra en el siguiente compás
EDITOR  Ctrl-S guardar y cargar · Ctrl-L cargar · Ctrl-Espacio marcha/paro · Ctrl-G ir al error · Ctrl-O pista · Esc toc
```

**Pestañas.** Lo que no tiene sitio propio va a las pestañas, que nunca
tapan otro panel. Al abrir una vista (la ocupación, el sidechain, las
lanes, el análisis de choques, las visualizaciones de panel del script)
se elige su pestaña, y la zona crece hasta lo que pide apretando la onda
y luego el tracker (que se desplaza y dice abajo `▲n ▼n`, las filas que
quedan arriba y abajo). Un clic en una pestaña la elige. Si no caben
todas, se acortan los nombres más largos y luego la fila se desplaza
hasta la elegida (`‹` y `›` dicen que hay más).

**Foco.** El panel con el foco lleva el borde resaltado (el color
`borde_foco`) y se queda las teclas. Alt y su número lo lleva a él:

| Tecla | Panel | Qué es tener el foco |
| --- | --- | --- |
| Alt-0 | archivos | El explorador de archivos (si no se veía, aparece; en una terminal estrecha, encima) |
| Alt-1 | código | El modo editar (también con el editor flotante) |
| Alt-2 | sample | El modo tocar |
| Alt-3 | tracker | El cursor del tracker (o el del piano roll, si está abierto) |
| Alt-4 | mezcla | ←→ pista, `m` mute y `s` solo en vivo |
| Alt-5 | efectos | ←→ pista |
| Alt-6 | lanes | El primer punto de la primera lane, elegido |
| Alt-7 | scope | El scope del master (←→ pista) |
| Alt-8 | espectro | El espectro del master (←→ pista) |
| Alt-9 | ocupación | La vista de ocupación, abierta y con su cursor |

Esc vuelve a donde se estaba (el editor o el modo tocar). Con el foco en
el explorador, la mezcla, los efectos, el scope o el espectro, las letras
que no usan no llegan al editor ni suenan; Ctrl, Alt y las F siguen
funcionando. Un clic en uno de esos paneles le da el foco, y el primer
clic en el editor sin el foco solo se lo devuelve (no mueve el cursor).
Si la terminal usa Alt y un número para sus pestañas (GNOME Terminal,
Konsole), cambia las teclas en `[teclas]` (`foco_archivos`, `foco_codigo`
... `foco_ocupacion`) o usa el menú Ver › Foco.

**Menús.** F10 abre la barra: Archivo, Editar, Pista, Transporte, Ver,
Ventanas y Ayuda, con todas las acciones de la paleta y su tecla. Lo que
tiene muchas entradas va en **submenús** (con `▸`): Archivo › Bloques,
Ranuras y Congelar; Editar › Buscar e ir; Pista › Cortes, Zoom de la onda
y Mandos MIDI; Transporte › Secciones; Ver › Foco, Editor y Dibujo;
Ventanas › la del editor, la del piano roll y Dispositivos. ←→ de menú en
menú, ↑↓ y Enter; **→ o Enter abren el submenú** a su lado y **← o Esc lo
cierran** (Esc otra vez, o F10, cierran el menú). Una letra va a la
siguiente entrada que empieza por ella, y Alt y la letra subrayada abre
ese menú. Con el ratón, un clic en un nombre lo abre, en una fila con `▸`
abre su submenú y en una entrada la ejecuta; un clic fuera lo cierra.
Ayuda › «Qué sabe hacer esta terminal» dice si hay truecolor, Unicode,
teclas al soltar y ratón, y dónde está la configuración.

**La onda del sample, en puntos o en barras.** La forma de onda de los
samples (en su panel, en la ventana sin editor y en la vista previa del
explorador) se dibuja con **puntos Braille**: dos columnas de puntos por
carácter, cada una con su trozo del sample, y cuatro filas, del mínimo al
máximo de su trozo (el cuádruple de resolución vertical que las barras).
Cada corte es una columna de puntos en su color, el que suena va en el
acento y el elegido en los números; un hueco sin corte se ve apagado y un
solape en el color de los avisos, igual que en barras. Para las barras de
bloques de antes (una por columna, con octavos de celda en los bordes):

```toml
[interfaz]
onda = "barras"   # o "puntos", lo de por defecto
```

Ver › Dibujo › «Onda: puntos o barras» lo cambia en la sesión. Con
`bajo_consumo` y sin `onda` en la configuración, la onda va en barras;
si fijas `onda`, manda también con el bajo consumo. Sin Unicode
(`ascii`), siempre en barras de ASCII.

**Scope y espectro del master.** Están **apagados** hasta que se piden, y
apagados no cuestan nada: ni el motor copia el master, ni se calcula la
FFT, ni se dibujan. Se piden sin tocar el script con **Alt-M** (Ver ›
«Scope y espectro del master», o en la paleta; `visuales` en `[teclas]`)
o dándoles el foco (Alt-7 el scope, Alt-8 el espectro), y salen como dos
pestañas más del dock (`8 espectro` y `7 scope`), en todos los tamaños;
Alt-M otra vez los quita. Solo se calcula la pestaña que se ve: con otra
elegida, el motor deja de copiar el master. Al pedirlos, la interfaz le
pide al motor que copie el master (no cambia el audio y entra al compás,
así que con el transporte parado esperan). Van a su propio ritmo,
`[interfaz] visuales_hz` (15 cuadros por segundo por defecto, de 1 a 60),
aparte del refresco general (`refresco`, 30): menos, gastan menos CPU y
escriben menos a la terminal (cuenta por SSH), y el espectro ve menos
golpes cortos; parado y en silencio no se rehacen. Las visualizaciones
que pide el script (`pista:scope{}`, `master():spectrum{}`, `inline =
true`) no cambian: se encienden solo si el script las pide y siguen al
refresco general. Con **`[interfaz] bajo_consumo = true`** (para la batería,
una terminal grande o por SSH) todo baja junto: el refresco general a 15
como mucho, el del scope y el espectro del master a la mitad de ese (7,
o menos si `visuales_hz` es menor), las del script uno de cada dos
cuadros, el scope y las ruedas sin Braille y la onda en barras (si no
fijas `onda`); la
entrada y el audio no cambian. El título del scope lleva el nivel eficaz de lo último
(`RMS -12.3 dB`, mono y sin ponderar: una idea del nivel, no sonoridad
LUFS). El **espectro**, con puntos, en escala
logarítmica de 30 Hz a 20 kHz y con el eje de frecuencias al pie (`50 100
200 500 1k 2k 5k 10k`), sube de golpe y baja despacio, así que no
parpadea. `[interfaz] espectro` elige `relleno` (por defecto), `linea`,
`barras` (lo que menos gasta) o `espectrograma`: el historial, con lo más
nuevo a la derecha, los graves abajo y la intensidad en la cantidad de
puntos y en el color (parado y en silencio se queda quieto). Ver › Dibujo ›
«Espectro: otro dibujo» los recorre en la sesión.

**Sin Unicode o sin color.** Con `[interfaz] ascii = true` (o un `LANG`
sin UTF-8), los bordes, los bloques de la onda y de los medidores, las
flechas y los símbolos pasan a ASCII (`+ - | # = . > < ^ v * x ! i ~`); la
onda y el espectro, a barras en ASCII, y el espectrograma a `.:-=#`. Sin
truecolor, los colores se acercan a la paleta de 256, como siempre. Si un
cuadro falla al dibujarse, sale una pantalla mínima y la línea de
mensajes lo dice; el audio no se para.

### El explorador de archivos

A la izquierda, un árbol con varias **raíces**, cada una con su nombre
delante y en este orden:

1. `[proyecto]`: la carpeta de samples del proyecto, `samples/` junto al
   script (si existe; y la de `samples =` del `.sampler`, si es otra);
2. `[global]`: la carpeta de samples global de `[samples] carpeta` en
   `config.toml` (por ejemplo `carpeta = "~/songsproject/samples"`,
   compartida entre canciones);
3. `[script]`: la carpeta del proyecto o del script.

Las rutas salen siempre completas: la carpeta del script se toma de la
ruta con que lo abriste (`tui --edit song.lua` desde su carpeta abre esa
carpeta), y una `carpeta` relativa en `config.toml` va respecto a la
carpeta de `config.toml`, nunca respecto a desde dónde se lanzó el
programa. (Antes, con un script abierto por su nombre a secas, el árbol
salía vacío.)

En cada carpeta: las carpetas, los scripts (`λ`), los proyectos (`◆`) y
los samples que se cargan (`♪`: WAV, FLAC, MP3, OGG y AIFF, también en
mayúsculas); el script del editor lleva `◂`. El audio que no se carga
(m4a, opus, aac...) sale **atenuado** con «formato no soportado: m4a», y
una nota cuenta los demás archivos que no son audio ni scripts. Una
carpeta vacía o que no existe lo dice con su ruta completa, y un error al
leerla, con su motivo. Un enlace que vuelve a una carpeta de arriba no se
sigue. Solo se lee una carpeta al abrirla, y de una carpeta enorme las
primeras 500 entradas (una fila dice cuántas quedan sin leer), así que
nunca para el dibujo; las cerradas no se leen. Lo que cambie en el disco
se ve al volver a abrir la carpeta, con `R` o con «Refrescar el
explorador» (menú Ver).

Alt-0 le da el foco (Esc lo devuelve) y Alt-E lo esconde o lo vuelve a
poner; en una terminal de menos de 120 columnas no cabe, y Alt-E (o Alt-0)
lo abre **encima** de lo demás, con el foco, hasta Esc. Con el foco:

| Tecla | Qué hace |
| --- | --- |
| ↑↓ (o `k` `j`), RePág/AvPág, Inicio/Fin (o `G`) | Elegir |
| → (o `l`) | Abre la carpeta (si ya está abierta, baja a lo de dentro) |
| ← (o `h`) | Cierra la carpeta, o sube a la que la contiene |
| Enter | Una carpeta, la abre o la cierra; un `.lua`, lo abre en el editor y lo carga; un `.sampler`, lo abre como proyecto; un sample, lo escucha |
| Espacio | Escucha el sample (en la voz aparte: no toca las pistas) y lo enseña en el panel del sample y al pie del árbol |
| `a` | **Añade al proyecto** el sample elegido (o la carpeta entera, o lo marcado con `m`): ver «Añadir samples al proyecto», abajo |
| `A` | Solo escribe `sample("...")` del elegido en el cursor, sin copiarlo |
| `m` | Marca o desmarca el sample o la carpeta (`●`) para añadirlos juntos |
| `n` | Un archivo nuevo junto al elegido (sin extensión, `.lua`) |
| `r` | Renombra el archivo elegido |
| Supr (o `d`) | Borra el archivo elegido, tras preguntar (`s` o Enter, sí; otra tecla, no) |
| `<` `>` | Más estrecho o más ancho (también Ctrl-Alt-←→) |
| `R` | Vuelve a leer lo abierto |
| Esc | Devuelve el foco (y cierra el de encima) |

Abrir un `.lua` con cambios sin guardar pide Enter otra vez (los descarta;
Ctrl-S antes para no perderlos). Las carpetas no se crean, renombran ni
borran desde aquí, y el script del editor no se borra. Con el ratón: un
clic elige (y da el foco), un clic en el icono de una carpeta la abre o la
cierra, dos clics hacen lo de Enter, la rueda recorre y **arrastrar su
borde derecho** cambia el ancho; **arrastrar un sample** (o una carpeta)
y soltarlo en el editor lo añade al proyecto como `a`. El ancho y si se ve
se guardan en `[interfaz]` (`ancho_explorador`, `explorador`).

#### Añadir samples al proyecto

Cada proyecto tiene su carpeta de samples, `samples/` junto al script, y
en el código las rutas van **relativas a ella**: `sample("amen.wav")`
encuentra `samples/amen.wav`, y la carpeta del proyecto se puede mover o
copiar entera.

- **Añadir** (`a`, «Añadir sample al proyecto» en el menú Archivo, o
  arrastrar al editor) **copia** el sample a `samples/` (la crea si no
  está) y, si es uno solo, escribe `sample("amen.wav")` en el cursor (un
  paso de deshacer). El original **nunca** se mueve ni se borra. Una
  carpeta se copia entera con sus subcarpetas (`samples/breaks/...`),
  solo el audio que se carga y sin seguir enlaces que salgan de ella; con
  varios marcados (`m`) se copian todos; en los dos casos no se escribe
  nada en el código.
- Lo que **ya está en el proyecto** no se copia: `a` solo lo escribe.
- **Solo referenciar** (`A`, «Referenciar sample sin copiar»): escribe el
  nombre con el que se encuentra, sin copiarlo. Si está en la carpeta
  global, avisa de que en otra máquina hace falta la misma; si no está en
  ninguna carpeta de samples, va con su ruta entera y avisa de que el
  proyecto **deja de poder moverse**.
- **Mismo nombre**: si en `samples/` ya hay un `amen.wav` igual, se usa
  ese; si es distinto, **nunca se sobrescribe**: la copia se llama
  `amen-2.wav` (o el primer número libre) y el mensaje lo dice.
- **Antes de copiar** se prueba a cargar (un WAV roto no se copia y dice
  por qué), se mira el nombre (sin caracteres raros, ocultos ni más de 255
  bytes) y el espacio libre. La copia es atómica (un temporal en la misma
  carpeta, volcado al disco y renombrado: nunca queda a medias), va en un
  hilo aparte con una **barra de progreso** en la línea de mensajes, y no
  para la interfaz ni el sonido.
- **Recoger** («Recoger los samples en el proyecto», menú Archivo): para
  proyectos de antes. Copia a `samples/` los samples que el script usa
  desde fuera del proyecto (con su ruta entera o de la carpeta global) y
  cambia su texto en el código, todo en un paso de deshacer. Los
  `sample(nombre)` que se calculan en el código no se tocan (lo dice).

El `.sampler` guarda las rutas, nunca el audio.

### El editor abajo, maximizado o flotante

El editor va abajo, a todo el ancho del centro, con todo lo de siempre
(modo vim, resaltado en vivo, autocompletado, errores, la línea ⓘ y las
visualizaciones `inline`).

- **Su alto**: arrastra su borde de arriba con el ratón (un clic sin
  moverlo le da el foco, como siempre), o Ctrl-Alt-↑ y Ctrl-Alt-↓ (una
  fila cada vez). Al menos 4 filas y siempre deja 6 al sonido; si el
  sonido se queda con poco alto, sus paneles se colocan como en una
  terminal más pequeña. Se guarda en `[interfaz] alto_editor`.
- **Maximizado**: Alt-Z le da todo el centro (los paneles del sonido no se
  ven; la cabecera y el audio siguen); Alt-Z otra vez lo devuelve.
- **Flotante**: Alt-W lo saca encima de todo, con su borde, y lo de detrás
  se sigue dibujando alrededor. Se mueve arrastrando su título o con
  Alt-Shift-flechas, y cambia de tamaño arrastrando su borde de abajo, el
  de la derecha o la esquina, o con Ctrl-Alt-flechas (↑↓ el alto, ←→ el
  ancho). Nunca sale de la ventana ni baja de 20×5. Sobre él, el ratón es
  solo del editor: no llega a lo que tapa. Alt-W lo devuelve abajo, y la
  próxima vez vuelve a donde se dejó (durante la sesión).

No es lo mismo que el editor en su propia ventana (`--split`), que sigue
igual. Todas estas teclas están en Ver › Editor y se cambian en
`[teclas]`: `editor_mas_alto`, `editor_menos_alto`, `mas_ancho`,
`menos_ancho`, `maximizar_editor`, `editor_flotante` y
`flotante_arriba`... `flotante_derecha`. **Ctrl-Alt-flechas** eran, dentro
del editor, ir al principio o al final del texto y de la línea; eso sigue
con Ctrl-Inicio y Ctrl-Fin (o Alt-< y Alt->) e Inicio y Fin.

### Leer el panel de efectos

En su pestaña (la primera en la mediana y la ancha), una columna por pista. Cada una dice:

| Lo que ves | Qué es |
| --- | --- |
| `drums` (resaltado) | La pista seleccionada (Ctrl-O cambia) |
| `MUTE`, `SOLO`, `(solo de otra)` | Mute o solo en vivo o del script; una pista que no suena porque otra está en solo |
| `· swing 58` | Swing de la pista |
| `· gate` | Modo gate (cada golpe dura su paso) |
| `· MIDI 1/36` | Manda sus golpes por MIDI (canal y nota del corte 1; en un instrumento, solo el canal) |
| `· ♪ C3 2/4` | Instrumento: su raíz, y las voces que suenan de las que tiene |
| `· ♪ acid C2 1/1` | Sintetizador (`synth`): su tipo, su raíz y sus voces (el panel del sample enseña sus parámetros, `∿` en los que se mueven) |
| `· formant 0`, `· formant -3` | Formantes al transponer con `%` |
| `· ⁘ 80 ms · 20/s`, `· ❄ 0.4 · 120 ms · 25/s` | Granos (tamaño y densidad) o congelado (posición); `∿` si se mueve con `ramp`/`lfo` |
| `· choke 1` | Grupo de choke |
| `· ▣ bateria` | Va al grupo `bateria` (`group`) |
| `vol 0.70 ███░░` y `→ d0.30 r0.15` | Volumen de la pista (`:gain`) y sus envíos al delay y a la reverb |
| `nivel ███░░`, `SAT` | Lo que suena ahora; `SAT` si la pista sola pasa de ±1 |
| `◇ 3 snare › crush 6b ÷1 · LP 800 Hz` | Efectos de ese corte (`cortes:fx`), que suenan antes que los de la pista. Si no caben, una línea: `◇ efectos en 1, 3 snare` |
| `› LP 3000 Hz q0.71` | Cada efecto de la pista, en orden |
| `∿cutoff` | Ese parámetro se mueve (`ramp`, `lfo` o `~` por paso) |
| `sin efectos` | Ni la pista ni sus cortes tienen efectos |

Detrás de las pistas, una columna por grupo: `▣ bateria ← kick, caja`
(sus pistas), su volumen, pan y envíos, su nivel y su cadena de efectos.
Si el script tiene macros, el título del panel las lista con su valor:
`macros: brillo 0.50 · eco 0.00`.

### El editor en su propia ventana

Con `--split`, el editor sale a una ventana de terminal aparte, que el
gestor de ventanas trata como cualquier otra (flotante, redimensionable,
en otro workspace). La ventana de siempre se queda con el motor, las
vistas, el modo tocar y el MIDI; el editor, con el texto, deshacer, el
autocompletado, el diagnóstico, la ayuda, los bloques, las ranuras y las
versiones. Son dos procesos que se hablan por un socket local; si se
cierra el editor, la principal sigue sonando, y si se cae la principal, el
editor sigue editando y guardando y se reconecta solo cuando vuelve.

```sh
cargo run -p tui -- --edit mi-cancion.lua --split [--new] [--allow-audio] [--allow-midi]
```

La principal abre el editor con el comando de `[editor] terminal` de
`config.toml`, al que añade `tui --window-editor mi-cancion.lua`:

```toml
[editor]
terminal = "kitty --class sampler-editor -e"
# terminal = "foot --app-id sampler-editor"
# terminal = ["alacritty", "--class", "sampler-editor", "-e"]
```

Sin esa línea, o por SSH (en otro panel de `tmux`), se abre a mano y
conecta con la principal de ese script que esté en marcha:

```sh
cargo run -p tui -- --window-editor mi-cancion.lua
```

Si el editor se cierra, F1 «Abrir el editor en su ventana» en la
principal lo vuelve a abrir; el nuevo recupera el texto, también lo que
estaba sin guardar. Solo hay un editor a la vez: uno nuevo sustituye al
anterior.

**Qué abre la ventana aparte.** Siempre el mismo script (y el mismo
`.sampler`) que la principal, con lo que haya en su editor:

- La principal le pasa la **ruta completa** del script o del proyecto, así
  que da igual en qué carpeta arranque la terminal nueva (`kitty
  --directory ~`, un servidor de terminal) o desde dónde abrieras la
  principal.
- **Lo no guardado no se pierde ni se guarda solo**: la ventana lee el
  archivo y, al unirse, se queda con el texto de la principal, que viaja
  por el socket. Desde ahí es un solo texto: lo que se escribe en una
  ventana llega a la otra, y Ctrl-S en cualquiera de las dos guarda el
  mismo archivo (con el guardado atómico de siempre).
- Si escribiste en la ventana aparte antes de que se uniera y la principal
  también tenía cambios sin guardar, se queda el texto de la principal y
  Ctrl-Z en la ventana aparte recupera lo tuyo.
- Un script nuevo que aún no está en el disco (`--new` sin guardar) se
  guarda antes de abrir la ventana, y lo dice.
- La ventana aparte **nunca abre la plantilla ni otro archivo**: si el
  script o el proyecto no existe (se borró, se movió, o la ruta escrita a
  mano no está desde esa carpeta), dice cuál y por qué, y espera a Enter
  antes de cerrarse para que se pueda leer. Si en el socket contesta la
  principal de otro script, lo dice y no se une.
- Con dos canciones abiertas a la vez, cada ventana aparte se une a la
  principal de su script, aunque los archivos se llamen igual.
- Si `[editor] terminal` fija una carpeta (`--directory`,
  `--working-directory`, `--cwd`...) que no existe, la principal avisa y
  no lanza nada; la carpeta no hace falta.

**Cambiar en caliente**, sin volver a arrancar y sin que deje de sonar:

- Con una sola ventana (`tui --edit`, sin `--split`), F1 «Abrir el editor
  en su ventana» lo saca a una terminal nueva, como `--split`: el editor
  de allí se lleva el texto (también sin guardar), el cursor y el
  historial de deshacer y rehacer, y esta ventana se queda con las vistas.
  Sin `[editor] terminal` en `config.toml`, dice el comando para abrirlo a
  mano; el primer editor que se conecte se lo lleva todo.
- F1 «Volver a meter el editor en la principal», desde cualquiera de las
  dos ventanas, cierra el editor de fuera y lo vuelve a poner en la
  principal con su texto, su cursor y su historial (Ctrl-Z sigue
  deshaciendo lo que se escribió allí), sin guardar nada. Sin editor
  conectado, la principal vuelve con el último texto que recibió.
- El historial que se lleva es el del editor: como mucho los últimos 200
  pasos (lo tecleado cuenta letra a letra; un cambio compuesto, como
  duplicar líneas o insertar un bloque, es uno).

- **Cargar** (Ctrl-L o F5) y **guardar y cargar** (Ctrl-S) mandan el
  texto a la principal, que lo carga como siempre: entra en el compás
  siguiente, y si tiene errores sigue sonando lo anterior y el error sale
  en el editor. Al pie del editor, una línea dice si está conectado, la
  marcha, el compás y el paso, y la pista y el corte seleccionados en la
  principal.
- **Las acciones del motor** (marcha/paro, mute, solo, metrónomo, cortes,
  secciones, variantes, exportar, las órdenes de F2 menos `bloque`, `linea` y `buscar`) se
  pueden lanzar desde la paleta del editor y se hacen en la principal.
  El explorador, el tap tempo, el informe de choques y las preguntas de
  grabar, saltar a una sección o remuestrear se abren en la principal:
  hay que ir a esa ventana. `etiquetar` pregunta en el editor.
- **El modo tocar** es de la principal, que con el editor fuera está
  siempre en él (Esc no vuelve al editor, y la línea de ayuda no lo
  ofrece). Sin el editor, sus vistas
  ocupan toda la ventana: arriba los menús y la cabecera con el transporte,
  el archivo y el enlace; la forma de onda grande de
  la pista seleccionada, con los cortes numerados en una fila aparte (el
  que suena y el elegido, resaltados) y al pie dónde empieza cada uno en
  ms; debajo, el tracker y a su derecha el mezclador (una tira por pista con su
  medidor vertical, el nivel en dB, el volumen, mute `M`, solo `S`, `SAT`
  si satura y los envíos, y la del master con `LIM` y `SAT`; con el
  ratón, un clic en la tira elige la pista y en `M` o `S` los cambia en
  vivo); el tracker, con todas las pistas a la vez (las columnas se
  estrechan para que quepan; si ni así, el título dice cuántas se ven); y
  debajo las pestañas. Tras analizar los choques de frecuencia (F1
  «Choques de frecuencia»), su tabla se queda en su pestaña al cerrar el
  informe: una fila por pareja de pistas y una columna
  por banda, con la puntuación en rojo si el choque es fuerte y en
  amarillo si es medio (`·`: suenan las dos sin chocar; `-`: banda vacía)
  y resaltadas las parejas de la pista seleccionada; si no cabe, la lista
  de choques del más fuerte al más débil. Al cargar otra cosa, avisa de
  que es de una carga anterior hasta que se vuelve a analizar.
- **Lo que cambia la principal en el texto** (etiquetar, `bpm`, el EQ
  sugerido, lo grabado, restaurar una versión) llega al editor como un
  solo cambio (Ctrl-Z lo deshace), sin guardar. Si en ese momento estás
  escribiendo en el editor, se queda lo tuyo y se avisa: haz el cambio
  otra vez.
- **Pegar**: con el editor en su ventana se usa la selección del propio
  terminal (el pegado con corchetes se pide al entrar y se quita al
  salir, también si hay un error). Varias líneas con su sangría entran tal
  cual y un solo Ctrl-Z lo deshace.
- **Seguridad**: el socket está en `$XDG_RUNTIME_DIR/sampler/` (carpeta
  0700, socket 0600, uno por script) y la principal rechaza conexiones de
  otro usuario; nada va por la red.

Para que Hyprland abra el editor flotante y de un tamaño cómodo, una regla
que lo reconozca por su clase (la que pone `--class` o `--app-id`). Con la
configuración en Lua (`~/.config/hypr/hyprland.lua`; va como `text`
porque no es un script del sampler):

```text
hl.window_rule({
  match = { class = "^sampler-editor$" },
  float = true,
  size = { 900, 700 },
})
```

O, en un `hyprland.conf` clásico:

```ini
windowrule = float, class:^(sampler-editor)$
windowrule = size 900 700, class:^(sampler-editor)$
```

(Los nombres de las reglas cambian entre versiones de Hyprland:
compruébalos en la documentación de la tuya.)

> **Usado en el tutorial:** [paso 2, Abrir un proyecto nuevo](PRIMERA-CANCION.md#paso-2-abrir-un-proyecto-nuevo).

### El espectro estéreo en su ventana

Ventanas › **«Espectro»** (también en la paleta, F1; `ventana_espectro`
en `[teclas]` le da una tecla, que no tiene por defecto) abre en otra
terminal el espectro del master **en estéreo**: dónde está cada
frecuencia en el panorama. Se abre con el mismo comando que el editor,
`[editor] terminal` de `config.toml`, y con la ruta completa del script.
Sin esa línea, o por SSH, la principal se queda esperando y dice el
comando para abrirla a mano:

```sh
cargo run -p tui -- --window-spectrum mi-cancion.lua
```

**Cómo se lee** (modo `campo`, el de siempre):

```text
┌ espectro estéreo · campo · mi-cancion.lua ───────────────┐
│ 5k                          │                            │
│ 2k                          │        ⣀⣤⣤⣀                │
│ 1k                ⢀⣤⣶⣿⣿⣶⣤⡀  │                            │
│500                          │                            │
│100                       ⣠⣴⣿⣿⣦⣄                          │
│ 50                          │                            │
│    L                        C                            R│
└──────────────────────────────────────────────────────────┘
```

- En vertical, la **frecuencia**, en escala logarítmica, con los graves
  abajo y su eje a la izquierda (`50 100 … 10k`).
- En horizontal, la **posición estéreo** de cada banda, con el centro (`C`)
  en la línea del medio: lo que suena igual por los dos lados se pega a
  esa línea; lo panoteado se va hacia `L` o hacia `R`, más cuanto más
  descompensado está. En el dibujo de arriba, el bombo (graves) al centro,
  algo en 1 kHz a la izquierda y algo en 2 kHz a la derecha.
- La **energía**: cuanto más fuerte la banda, más ancha la mancha, más
  puntos y otro color (tenue, el de la onda, el acento). Sube de golpe y
  baja despacio, como el espectro del master, así que no parpadea.
- El paneo de una banda sale de los dos canales: (R − L) / (R + L) con
  sus amplitudes. Una reverb o un chorus muy anchos no se ven como «muy
  abiertos» sino como lo que dan de media en cada banda; la fase entre
  canales no se mira.

**`m` cambia al modo `espejo`**: el canal izquierdo a la izquierda del
centro y el derecho a la derecha, con los graves junto al centro y los
agudos hacia fuera (el eje, al pie, en espejo) y el nivel de abajo
arriba. Sirve para comparar los dos canales banda a banda. El modo se
guarda en `[interfaz] espectro_modo` (`"campo"` o `"espejo"`). `q`, Esc o
Ctrl-Q cierran la ventana (la principal sigue), y Ventanas › «Cerrar la
ventana del espectro» la cierra desde la principal.

**Lo que cuesta.** Cerrada, **nada**: el motor no copia el master en
estéreo y no se calcula ni se manda nada. Abierta, el motor copia el
master tras el limitador (no cambia el sonido) y la principal calcula dos
FFT (una por canal) al ritmo de `[interfaz] visuales_hz` (15 por segundo;
con `bajo_consumo`, 7) y le manda a la ventana solo las bandas ya
calculadas (96 por canal, menos de 1 KB por cuadro), nunca audio; la
ventana solo dibuja cuando llega algo. Parado y en silencio, nada se
mueve. Si la ventana va lenta, se pierden cuadros en vez de acumularse.

**Más:**

- Es una ventana, no una pestaña: el scope y el espectro del master
  (Alt-M) siguen en el dock, aparte.
- Sin Unicode (`[interfaz] ascii`, o un `LANG` sin UTF-8) dibuja con
  `. : - = #`; por debajo de 24×8 dice que es demasiado pequeña.
- Solo hay una a la vez: Ventanas › «Espectro» con una abierta avisa.
- Igual que las otras ventanas aparte: si contesta la principal de otro
  script u otra versión, lo dice y espera a Enter; si la principal se
  cierra, la ventana lo dice y se cierra; si `[editor] terminal` fija una
  carpeta que no existe, no se lanza.
- Se abre con el mismo comando que el editor, así que tiene su misma
  clase de ventana (`--class`, `--app-id`) y le valen las mismas reglas
  del gestor de ventanas (flotante, tamaño).

### Renderizar a WAV

Sin abrir la interfaz, un script de Lua:

```sh
cargo run -p tui -- --script scripts/ejemplos/01-ritmo-basico.lua --render renders/ritmo.wav --bars 4
```

Un WAV con un patrón en mini-notación, sin Lua:

```sh
cargo run -p tui -- renders/synth_break.wav --render renders/patron.wav \
  --pattern "1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ." --slices 8 --bpm 170 --bars 4
```

Opciones de `--render` con `--pattern`: `--slices N` (cortes a detectar, 8
por defecto), `--bpm B` (120), `--bars M` (4), `--min-gap MS` (separación
mínima entre cortes, 40) y `--detector flux|energy` (flux). `--metronome`
(también con `--script`) añade el clic del metrónomo al render; sin él, el
render nunca lo lleva, aunque el script llame a `metronome(true)`. Imprime los
cortes detectados con su posición en ms.

Con `--script`, `--from N` empieza el render en el compás N (desde 0, como
la barra de estado), como si la canción hubiera llegado hasta él: las
vueltas de `every`, las rampas, los `lfo()` y la sección de la línea de
tiempo son las de ese compás. `--bars M` cuenta desde ahí; sin `--bars`,
con línea de tiempo, hasta su final:

```sh
cargo run -p tui -- --script canciones/tema.lua --render renders/drop.wav --from 16 --bars 8
```

Desde la interfaz, la orden `exportar` (F2) hace lo mismo con lo que está
cargado.

El WAV sale en 16 bits salvo que se pida otro formato: `--bits 24` o
`--bits 32f` (coma flotante, sin recortar), y `--dither` añade ruido TPDF
de un escalón antes de redondear (en 16 o 24 bits; siempre el mismo, así
dos renders iguales dan el mismo archivo). En `exportar`, las palabras
`24bits`, `32f` y `dither`, en cualquier sitio. El render se escribe a
trozos: dura como mucho dos horas.

**Remuestrear** es grabar la salida de una pista (o del master) como un
sample nuevo para volver a cortarlo y tocarlo. Con `--track pista` (y
`--script`), `--render` graba solo esa pista, como si estuviera en solo:
con sus efectos, su volumen, sus envíos y la cola de los buses (y el
limitador). Sin `--bars`, dura lo que la pista tarda en repetirse. En la
interfaz, «Remuestrear la pista seleccionada» (paleta) o la orden
`remuestrear` (ver la línea de órdenes) lo dejan en la carpeta de samples,
listo para `sample("drums-remuestreo.wav")`.

Para escuchar en otra máquina: `scp laptop:~/sampler/renders/ritmo.wav .`

> **Usado en el tutorial:** [paso 13, Guardar, versiones y exportar](PRIMERA-CANCION.md#paso-13-guardar-versiones-y-exportar).

### Choques de frecuencia entre pistas

Dos pistas que suenan a la vez en la misma zona del espectro se tapan (el
bajo y el bombo en 60-100 Hz, la caja y una voz en 1-3 kHz). El análisis lo
mide sin escuchar y sin tocar lo que suena:

```sh
cargo run -p tui -- --script canción.lua --analyze-masking
```

En la interfaz, «Choques de frecuencia» (paleta) analiza lo último cargado
y abre el informe: un choque por fila (pareja, banda y puntuación), el
resumen del elegido, el EQ sugerido para la pista que cede y debajo la
tabla pareja × banda (`·` sin choque, `-` banda en la que una de las dos
casi no suena). Escribir filtra por pista o banda; Esc cierra.

**Aplicar una sugerencia**: Enter sobre un choque propone el EQ de la pista
que cede (sin tocar nada todavía) y Enter otra vez inserta la línea
`track("bass"):fx("eq", {...})` en el editor, justo después de donde se
define la pista (y de su cadena de `:steps`, `:fx`...). No se guarda ni se
carga: Ctrl-S lo guarda y lo carga, Ctrl-Z lo quita de una vez y Esc antes
del segundo Enter lo cancela. Si la pista ya tiene 4 efectos, lo avisa (al
cargar, el EQ no cabría; sigue sonando lo anterior). Vuelve a analizar
después para ver cuánto ha bajado el choque.

Cómo se mide: cada pista se renderiza offline en solo (con sus efectos,
envíos y el limitador, como al remuestrear) durante un ciclo entero de la
canción (lo que tarda en repetirse, o la línea de tiempo), con el mismo
tope de 256 compases que la exportación. Su espectro se mide en 30 bandas de
tercio de octava (25 Hz a 20 kHz) en ventanas de 50 ms cada 25 ms. En cada
ventana:

- Una pista está **activa** en una banda si no queda más de **30 dB** por
  debajo de su propio máximo (el de esa pista en cualquier banda y momento).
  Así lo flojo de una pista cuenta igual que lo fuerte de otra, y las colas
  casi mudas no.
- Si las dos están activas, su **cercanía** vale 1 con el mismo nivel y baja
  en línea recta hasta 0 cuando las separan **9 dB** (a esa distancia una
  ya tapa a la otra).
- La **puntuación** de la banda (0 a 1) es la media de la cercanía
  ponderada por la energía de las dos en cada ventana: pesan más los
  momentos fuertes.
- Una banda en la que una de las dos casi no suena (su energía queda
  **30 dB** por debajo de la de su propia banda más fuerte) no se puntúa:
  para chocar, las dos tienen que sonar ahí de verdad, no solo con el
  chasquido de un ataque. Se informa desde **0,25**; el resumen dice
  «leve» hasta 0,4, «medio» hasta 0,6 y «fuerte» desde ahí.

**Sugerencias.** En cada choque, una pista manda y la otra cede: la
primera de `priority({ "kick", "bass", ... })` (una de la lista manda sobre
las que no están) y, sin lista o entre dos que no están, la que suena más
fuerte en esa banda. La que cede recibe un `fx("eq", {...})` con como mucho
4 recortes en campana: uno por zona que choca (bandas seguidas, un recorte
más ancho, con menos Q; una sola banda, Q 4,3), de 2 dB en un choque de
0,25 a 4 dB desde 0,75, y si hay más de 4 zonas, las 4 que más chocan. El
informe los escribe como una línea de Lua lista para pegar:

```
sugerencias (priority: kick; las demás, por su nivel):
  track("bass"):fx("eq", { freq1 = 63, gain1 = -3.5, q1 = 1.4 })
    -- 50-80 Hz: -3.5 dB, q 1.4 (frente a kick, 0.68)
```

Por debajo de unos 60 Hz la ventana de 50 ms no separa bien los tercios de
octava: un choque allí sale también en las bandas vecinas. Analizar una
canción larga tarda (cada pista se renderiza entera).

> **Usado en el tutorial:** [paso 11, Un bajo que no choque con el bombo](PRIMERA-CANCION.md#paso-11-un-bajo-que-no-choque-con-el-bombo).

### Proyectos

Un proyecto (`.sampler`) es un archivo de texto con el script, la carpeta
de samples y el tempo:

```text
# proyecto del sampler
script = cancion.lua
samples = /home/yo/samples/breaks
bpm = 170
etiqueta = amen.wav 8 1 kick
etiqueta = amen.wav 8 3 snare
partir = amen.wav 8 180.25
unir = amen.wav 8 7
corte = amen.wav 8 3 412.5
```

Las rutas relativas lo son a la carpeta del proyecto. Con `samples`,
`sample("amen.wav")` busca en esa carpeta. El `bpm` es el tempo por
defecto: si el script llama a `bpm()`, manda el script. Cada `etiqueta`
nombra un corte: sample (como se escribe en `sample("...")`), número de
cortes (la `n` de `slice(n)`: con otro número los cortes son otros y no se
aplica, y al cargar se avisa: `⚠ la etiqueta «kick» de amen.wav es de
slice(8) y este script usa slice(6): no se aplica`), corte y nombre. Así `steps("kick . snare .")` funciona sin
`:name()` en el script; si el script nombra el mismo corte, manda el
script. Cada `corte` es un ajuste manual (ver el modo tocar): el corte 3 de
`slice(8)` empieza en 412,5 ms, diga lo que diga el detector. Los
ajustes se leen tal cual y todos a la vez: cada uno se compara con sus
vecinos ya ajustados, así que da igual en qué orden se hicieran. Si uno
no cabe (un proyecto editado a mano), la carga lo avisa y no lo aplica
(de dos que chocan, el de la derecha); los demás se quedan como están. `partir` añade un
corte que empieza en esos ms y `unir` quita la marca de un corte (el
anterior se alarga); se aplican en orden, justo después de detectar, y los
`corte` y las `etiqueta` van con la numeración que queda. Para un sample
cortado en rejilla (`slice_grid(16)`), el número de cortes se escribe
`rejilla16`. Se abre con `tui --edit proyecto.sampler` o con la orden
`abrir`.

**Guardar nunca deja un archivo a medias.** El script (Ctrl-S), el
proyecto, los bloques, las ranuras, la configuración, el historial y lo
que se exporta a WAV se escriben primero a un temporal oculto en la misma
carpeta (`.<nombre>.<número>.sampler-tmp`) y luego se ponen en su sitio
de una vez: si se va la luz o se llena el disco a mitad, queda el archivo
de antes. Se conservan sus permisos, y un archivo de solo lectura no se
sobrescribe (sale el aviso «no se pudo guardar»). Si el archivo es un
enlace simbólico, se escribe en su destino y el enlace se queda. Un
temporal que quedó de un guardado que no terminó se borra en el siguiente
guardado de ese archivo.

> **Usado en el tutorial:** [paso 2, Abrir un proyecto nuevo](PRIMERA-CANCION.md#paso-2-abrir-un-proyecto-nuevo) · [paso 13, Guardar, versiones y exportar](PRIMERA-CANCION.md#paso-13-guardar-versiones-y-exportar).

## 2. Atajos de teclado

### Interfaz

| Tecla | Qué hace |
| --- | --- |
| Ctrl-S | Guardar el script y cargarlo (entra en el siguiente compás) |
| Ctrl-L o F5 | Cargar el texto del editor sin guardar |
| Ctrl-Espacio, Ctrl-T o F8 | Marcha / paro del secuenciador (también en el modo tocar; arranca en el cue si hay uno) |
| Shift-Ctrl-Espacio o F9 | Fijar el cue: el siguiente arranque empieza ahí (ver «Arrancar desde un compás: el cue») |
| F12 | Pánico: silencia al instante todo lo que suena; el secuenciador sigue (ver «Botón de pánico») |
| Shift-F12 | Pánico en pausa: además no suena nada nuevo hasta volver a pulsarla |
| Ctrl-G | Ir a la línea del error |
| Alt-G | Ir a una línea (escribe el número y Enter) |
| Ctrl-F | Buscar en el script (escribe el texto y Enter) |
| F6 / F7 | Siguiente / anterior de lo buscado |
| Ctrl-O | Siguiente pista (la de la vista del sample y del modo tocar) |
| Esc | Entrar / salir del modo tocar (con el autocompletado o la paleta abiertos, solo los cierra) |
| F1 | Paleta de comandos (ver más abajo) |
| F10 | Barra de menús (ver «La pantalla: tamaños, pestañas, foco y menús») |
| Alt-1 … Alt-9 | Foco en un panel: código, sample, tracker, mezcla, efectos, lanes, scope, espectro, ocupación |
| F2 | Línea de órdenes |
| F3 | Recargar el archivo si cambió fuera del editor |
| F4 | Abrir el autocompletado (ver más abajo) |
| Ctrl-Q | Salir (dos veces si hay cambios sin guardar) |

Con un cambio externo pendiente, Ctrl-S pide un segundo Ctrl-S antes de
sobrescribir. F3 guarda antes tu texto sin guardar en
`<nombre>.sin-guardar.lua`.

> **Usado en el tutorial:** [paso 2, Abrir un proyecto nuevo](PRIMERA-CANCION.md#paso-2-abrir-un-proyecto-nuevo).

### Arrancar desde un compás: el cue

Para ensayar un trozo sin volver cada vez al principio, fija un **cue**
con Shift-Ctrl-Espacio (o F9, o «Fijar el cue» en la paleta):

- Con la canción en marcha, el cue es el compás que suena.
- Con la canción parada, el compás del cursor del tracker («Editar los
  efectos de un paso desde el tracker»: la fila elegida en la vuelta que
  se ve). Sin el cursor abierto, el compás en que se paró.
- Con secciones (`arrange`), siempre el principio de una entrada de la
  línea de tiempo: la que suena o en la que se paró.

Desde entonces, Ctrl-Espacio (marcha) arranca en el cue, cada vez, hasta
que lo borres con «Borrar el cue» en la paleta. Suena como si la canción
hubiera llegado hasta ahí: `every`, los ciclos de compases, `chance`, las
rampas de `ramp()` y `bpm_ramp()`, los `lfo()` y la sección que toca
siguen por donde irían. La barra de estado lo enseña (`⏮ cue compás 8`, o
`⏮ cue drop (entrada 2)`) y, con secciones, la línea de tiempo lo marca
delante de su entrada (`⏮ drop 4`). Los compases se cuentan desde 0, como
en la barra de estado. Funciona igual desde la ventana del editor con
`--split`: las teclas van a la principal por el socket. Un `Start` de
reloj MIDI de entrada sigue arrancando desde el principio.

El render offline arranca en un compás con `--from N` (ver «Renderizar a
WAV»).

**Shift-Ctrl-Espacio y la terminal.** Sin ayuda, la terminal manda
Ctrl-Espacio y Shift-Ctrl-Espacio como el mismo byte (NUL): los dos son
marcha. Para distinguirlos hace falta el protocolo de teclado de kitty
(kitty, foot, WezTerm, Ghostty, Alacritty y otras lo tienen y la interfaz
lo pide sola) o, dentro de tmux (3.2 o más nuevo), las teclas extendidas
en `~/.tmux.conf`:

```
set -g extended-keys always
set -g extended-keys-format csi-u
set -as terminal-features 'xterm*:extkeys'
```

(`extended-keys-format` es de tmux 3.5; en uno más viejo, sin esa línea.
Cambia `xterm*` por el `TERM` de la terminal de fuera si es otro, y
reinicia el servidor de tmux con `tmux kill-server`.) Si aun así no llega,
F9 hace lo mismo, y en `[teclas]` se le puede dar otra (`cue = "alt-c"`).

> **Usado en el tutorial:** [paso 13, Guardar, versiones y exportar](PRIMERA-CANCION.md#paso-13-guardar-versiones-y-exportar).

### Botón de pánico

Cuando algo se desmadra (una nota que no se suelta, un bucle de corte que
no para, demasiadas voces), **F12** corta al instante, con el fundido
mínimo de 1,5 ms para no hacer clic, todo lo que suena: la voz de cada
pista, los pads, las notas de los instrumentos, los sintetizadores, las
nubes de granos, la preescucha y las colas de los efectos de corte
(`cortes:fx`); y apaga sus notas MIDI de salida. El secuenciador y el
compás no se tocan: lo siguiente (el próximo paso, una tecla) entra como
siempre.

**Shift-F12** es la **pausa**: silencia igual y además no deja nacer
ninguna voz (ni los pasos del secuenciador, ni pads, notas, granos o
preescucha) hasta que la vuelvas a pulsar. Mientras, la canción sigue
contando compases (al reanudar suena donde iría), el metrónomo sigue
sonando y la barra de estado dice `PÁNICO: pausa`. F12 en plena pausa
silencia y la deja puesta.

Las dos funcionan con cualquier cosa abierta (paleta, explorador,
cursores del tracker o de la vista de ocupación), en el editor, en el
modo tocar y desde la ventana del editor con `--split` (van a la
principal). Los envíos (delay y reverb) acaban su cola: son efectos de la
pista, no de la voz. Se cambian en `[teclas]` (`panico`, `pausa_panico`)
y están en la paleta. F12 la usan algunas terminales desplegables (Guake,
Yakuake) para mostrarse; si es tu caso, dale otra (`panico = "alt-p"`).

**Límite de voces.** Aparte del límite de cada pista (`voices` de un
instrumento o un sintetizador), hay uno entre todas las pistas para que
no se sature la máquina: 64 notas de instrumento y voces de sintetizador
a la vez, cambiable en `[voces] limite` (de 1 a 256). Al llegar, una
nota nueva roba la más antigua de cualquier pista (que hace el fundido
mínimo y suelta su nota MIDI), aunque la suya tenga sitio. Un
sintetizador monofónico que ya suena no ocupa otra. La voz de cada pista
de cortes (una por pista) y los granos (hasta 32 por pista) no cuentan.
El render offline (`--render`, `exportar`) usa siempre 64.

### Ayuda contextual

En el modo editor, la última línea del editor (`ⓘ ...`) explica lo que hay
bajo el cursor: sobre el nombre de una función o un método, su firma y qué
hace; dentro de una llamada, el parámetro en el que estás (y el efecto
elegido en `fx("...")`, en `cortes:fx(cuál, "...")` o en
`chance(p, "...")`); dentro de la tabla de `fx("efecto", { ... })` (o de
`cortes:fx(cuál, "efecto", { ... })`), los parámetros del efecto y, tras
`clave =`, el rango y el valor por defecto de ese parámetro. Sale del mismo registro que
la sección 4.

### Diagnósticos mientras escribes

Al dejar de escribir un momento (300 ms, `linter_ms` en `[editor]`), el
editor revisa el código **sin ejecutarlo** y marca lo que está mal. Nada
de esto carga el script ni cambia lo que suena: eso sigue pasando solo con
Ctrl-S o Ctrl-L.

- **Sintaxis**: un paréntesis o un `end` que falta, una cadena sin cerrar,
  un número mal escrito... Lo que no se cierra se marca en la línea que lo
  abre («falta «end» para cerrar el «function» de la línea 3»).
- **Uso de la API**, solo con lo que está escrito tal cual (un número, una
  cadena, una tabla `{ ... }`): una función o un método que no existe
  (`trak("a")`: «¿quisiste decir «track»?»), un parámetro que no es del
  efecto (`{ cutof = 800 }`), un valor que no está en su lista
  (`type = "lowpas"`), un texto o `true` donde va un número, `ramp()` o
  `lfo()` donde no se admiten, y un número fuera del rango de la tabla de
  la sección 4. Lo que depende de variables o de código que se ejecuta no
  se mira: si escribes `{ cutoff = c }`, no se sabe qué vale `c`. Si el
  script usa `_G`, `load` o `setmetatable`, no se avisa de nombres
  desconocidos (pueden salir de cualquier parte).

Tres gravedades, con su marca en el margen (la primera columna de los
números de línea) y su color en el subrayado:

| Marca | Gravedad | Qué quiere decir |
| --- | --- | --- |
| `●` (`E` en ASCII) | error | falla seguro al cargar (o al llegar a esa línea) |
| `▲` (`W`) | aviso | casi seguro que falla: un número fuera del rango; también los avisos de la notación de `steps()` y `melody()` |
| `•` (`i`) | pista | parece un despiste, pero no se puede saber del todo: un método de otro objeto (`amen:steps(...)` cuando `amen` son unos cortes) |

Con el cursor en una línea marcada, la línea `ⓘ` del pie dice el mensaje
entero (en vez de la ayuda de la función). La cabecera cuenta los de cada
gravedad (`●2 ▲1`). **Alt-J** y **Alt-K** llevan al diagnóstico siguiente
y al anterior (dan la vuelta; en vim, `]d` y `[d`; se cambian en `[teclas]`
con `diagnostico_siguiente` y `diagnostico_anterior`), y **Ctrl-G** va al
error de la última carga o, si no lo hay, al primer error del texto. Con
`linter = false` en `[editor]` no se revisa nada (los avisos de la
notación siguen).

Para revisar archivos fuera del editor (tus canciones, por ejemplo):
`cargo run -p script --example lint -- canción.lua otra.lua` escribe cada
diagnóstico como `archivo:línea:columna: gravedad: mensaje`.

### Paleta de comandos (F1)

F1 abre una lista con todas las acciones del editor. Escribe para
filtrarla (vale cualquier trozo de cada palabra, sin tildes: `baj lin`
encuentra «Bajar líneas»), elige con ↑ ↓, Enter ejecuta y Esc cierra. La
última acción usada sale la primera, así que repetirla es F1 y Enter. Las
acciones nuevas van en la paleta en vez de en atajos de teclado.

<!-- paleta:inicio (generado desde tui/src/palette.rs) -->

| Acción | Qué hace | Atajo |
| --- | --- | --- |
| Deshacer | Deshace el último cambio del texto | Ctrl-Z o Ctrl-U |
| Rehacer | Rehace lo último deshecho | Ctrl-R |
| Comentar o descomentar líneas | Pone o quita `-- ` en la línea del cursor o en las seleccionadas | — |
| Duplicar líneas | Copia la línea del cursor (o las seleccionadas) debajo | — |
| Subir líneas | Mueve la línea del cursor (o las seleccionadas) una arriba | — |
| Bajar líneas | Mueve la línea del cursor (o las seleccionadas) una abajo | — |
| Subir el número del cursor | El número del cursor (o el primero a su derecha en la línea) sube un paso, con el rango del parámetro si lo es; las pulsaciones seguidas son un paso de deshacer, Esc lo deja como estaba y al parar se carga. Con el ratón: Ctrl y la rueda sobre el número | Alt-A (vim: Ctrl-A) |
| Bajar el número del cursor | Como «Subir el número del cursor», hacia abajo | Alt-X (vim: Ctrl-X) |
| Subir el número del cursor (diez pasos) | Como «Subir el número del cursor», de diez pasos en diez | Alt-Shift-A |
| Bajar el número del cursor (diez pasos) | Como «Bajar el número del cursor», de diez pasos en diez | Alt-Shift-X |
| Ir al principio del texto | Lleva el cursor a la primera línea del script (con Shift, selecciona hasta allí) | Ctrl-Inicio |
| Ir al final del texto | Lleva el cursor al final de la última línea (con Shift, selecciona hasta allí) | Ctrl-Fin |
| Ir a la línea | Abre «linea » para escribir el número de línea; Enter lleva el cursor a su principio | Alt-G |
| Buscar | Abre «buscar » para escribir el texto (tal cual; sin mayúsculas, no las distingue); Enter va al primero desde el cursor y los resalta todos; «buscar» sin texto quita el resaltado | Ctrl-F |
| Buscar el siguiente | Va a la siguiente vez que sale lo buscado (al final, vuelve al principio) | F6 |
| Buscar el anterior | Va a la vez anterior que sale lo buscado (al principio, vuelve al final) | F7 |
| Autocompletar | Abre el autocompletado en el cursor | F4 |
| Guardar y cargar | Guarda el script y lo carga (entra en el siguiente compás) | Ctrl-S |
| Cargar sin guardar | Carga el texto del editor sin guardarlo | Ctrl-L o F5 |
| Marcha / paro | Arranca o para el secuenciador (en el cue, si hay uno) | Ctrl-Espacio o Ctrl-T o F8 |
| Fijar el cue | El siguiente arranque empieza ahí: el compás que suena (con secciones, su entrada) o, parado, el del cursor del tracker | Shift-Ctrl-Espacio o F9 |
| Borrar el cue | Vuelve a arrancar desde el principio | — |
| Ir al error | Lleva el cursor a la línea del error de la última carga; sin él, al siguiente diagnóstico del texto (los errores antes) | Ctrl-G |
| Diagnóstico siguiente | Lleva el cursor al siguiente error, aviso o pista del linter o de la notación (da la vuelta); en vim, ]d | Alt-J |
| Diagnóstico anterior | Lleva el cursor al diagnóstico anterior (da la vuelta); en vim, [d | Alt-K |
| Siguiente pista | Selecciona la pista siguiente (vista del sample y modo tocar) | Ctrl-O |
| Modo tocar | Entra o sale del modo tocar | Esc |
| Recargar del disco | Recarga el archivo si cambió fuera del editor | F3 |
| Exportar la mezcla | Renderiza la canción entera a `<script>-mezcla.wav` | — |
| Línea de órdenes | Abre la línea de órdenes (exportar, guardar, abrir, muestras) | F2 |
| Mute de la pista | Silencia la pista seleccionada, o la vuelve a dejar sonar (en vivo, sin esperar al compás) | m (modo tocar) |
| Solo de la pista | Pone la pista seleccionada en solo, o se lo quita (en vivo) | s (modo tocar) |
| Quitar mute y solo | Quita todos los mute y solo en vivo (los del script siguen) | — |
| Detectar el BPM del sample | Propone el tempo y los compases del sample de la pista; Enter pone bpm() en el script | — |
| Notas de los cortes | Lista la nota de cada corte de la pista en cifrado americano (C#4), con sus cents si está desafinada | — |
| Tonalidad del sample | Analiza la tonalidad del sample de la pista (las tres más probables, la raíz y la confianza): r la pone de raíz del instrumento, i inserta un instrumento con ella, k propone key() para la canción | Ctrl-K en el explorador |
| Vista del sidechain | Enseña o quita, por cada EQ dinámico y compresor, quién lo dispara, cuánto reduce ahora y sus curvas (disparo y reducción) en tiempo real | — |
| Lanes de automatización | Enseña o quita las lanes de la pista seleccionada (pista:auto): su curva, sus puntos y el cursor de lo que suena, en tiempo real | — |
| Grabar lanes (touch) | Arma o desarma la grabación de lanes: con el transporte en marcha, mover un mando MIDI asignado a un parámetro con lane (o arrastrar en vertical sobre su curva en el panel) graba sus valores; al soltar (o con el mando 0,6 s quieto), la toma simplificada sustituye a los puntos de ese tramo en el código | — |
| Metrónomo | Enciende o apaga el clic en cada pulso (no entra en lo exportado salvo que se pida) | — |
| Reiniciar medidores | Pone a cero los medidores y quita los avisos de limitador y saturación | — |
| Etiquetar el corte seleccionado | Abre «etiquetar N » para escribir la etiqueta (kick, snare...); se guarda en el proyecto | — |
| Preescuchar el corte seleccionado | Lo toca en una voz aparte, sin pasar por la pista ni tocar el script | espacio (modo tocar) |
| Adelantar el corte 5 ms | Mueve 5 ms antes el inicio del corte seleccionado (o lo que elija «Cambiar qué mueven las teclas del corte»), sin tocar a los demás; se escribe en el código: slice({ {inicio, fin}, ... }) | , (modo tocar; < 1 ms) |
| Retrasar el corte 5 ms | Mueve 5 ms después el inicio del corte seleccionado (o lo que elija «Cambiar qué mueven las teclas del corte») | . (modo tocar; > 1 ms) |
| Cambiar qué mueven las teclas del corte | Lo que mueven , . < > del corte seleccionado: el inicio, el final, el corte entero o la marca compartida (con ella se mueven también los vecinos que empiezan o acaban ahí, como Alt o Ctrl con el ratón) | b (modo tocar) |
| Quitar el ajuste del corte | El corte seleccionado vuelve a empezar donde lo pone el detector (solo los ajustes de un proyecto antiguo; los cortes escritos en el código se cambian en el código) | — |
| Corte siguiente | Selecciona el corte siguiente de la pista (sin tocarlo) | — |
| Corte anterior | Selecciona el corte anterior de la pista (sin tocarlo) | — |
| Partir el corte seleccionado | Añade un corte en su mitad (se escribe en el código; los cortes siguientes se corren uno); con el ratón, clic derecho en la onda lo pone ahí | n (modo tocar) |
| Unir el corte seleccionado con el anterior | Lo quita y el anterior se alarga hasta donde acababa este (se escribe en el código); con el ratón, clic derecho en su marca | Supr (modo tocar) |
| Acercar la vista del sample | Ve la mitad del sample alrededor del corte seleccionado, para ajustar los cortes con más detalle (también la rueda del ratón sobre la onda) | + (modo tocar; Shift-←→ desplaza) |
| Alejar la vista del sample | Ve el doble del sample (hasta verlo entero) | - (modo tocar) |
| Ver el sample entero | Quita el zoom de la vista del sample | — |
| Grabar lo tocado | Abre «grabar 1»: graba N compases de lo que tocas (pads o MIDI) en la pista seleccionada, desde el compás siguiente, y lo escribe como steps("...") en el cursor; otra vez, para antes | — |
| Tap tempo | Golpea el pulso con espacio (media de los últimos 8 golpes); Enter pone bpm(N) en el script | espacio (al golpear) |
| Macros | Mueve en vivo las macros del script (`macro()`): ↑↓ elegir, ←→ y -+ mover, 0-9, Esc | — |
| MIDI learn | Elige un parámetro que se mueve (efecto, volumen, pan, envío, sintetizador o bus) y mueve un mando: queda asignado, con su rango y su curva, y se guarda en el proyecto | — |
| Mandos MIDI | Lista de los mandos asignados (parámetro, CC, canal, rango y curva): Supr borra, c cambia la curva, l asigna otro mando, Enter cambia el rango | — |
| Exportar los mandos MIDI a la configuración | Escribe los mandos en [midi] mandos de config.toml: los usa un proyecto que no tiene los suyos | — |
| Editar los efectos de un paso en el tracker | Cursor en el tracker: ↑↓ paso, ←→ pista, Enter escribe los efectos del paso (lp=800,q=4 crush=6) en su token del código y carga, Supr los quita, Esc sale; un paso de deshacer | — |
| Pánico: silenciar todo lo que suena | Corta al instante todas las voces (cortes, pads, notas, sintetizadores, granos, preescucha y las colas de los efectos de corte) sin parar el secuenciador: lo siguiente entra como siempre. Funciona con cualquier cosa abierta | — |
| Pánico en pausa (otra vez: reanudar) | Como el pánico, y además no deja sonar nada nuevo (pasos, pads, notas, preescucha) hasta reanudar; el secuenciador y el compás siguen contando y el metrónomo suena | — |
| Vista de ocupación | Enseña u oculta la rejilla de qué pista suena en cada paso (una fila por pista, Σ cuántas suenan y los pasos vacíos resaltados), de lo que toca el secuenciador; con el editor en su ventana, en la principal | — |
| Piano roll | Enseña u oculta el piano roll de la pista seleccionada: notas (o cortes) en vertical y pasos en horizontal, con su duración, volumen, acordes, la escala de key() y las variaciones de every/chance; de lo que toca el secuenciador | — |
| Editar en el piano roll | Cursor en el piano roll: flechas, Enter pone una nota, Supr la quita, +/- semitono, </> octava, ]/[ duración, ,/. mover, V/v volumen, d duplica, s o Shift-←→ selecciona, Espacio la oye, g rejilla, z/Z zoom, Esc sale; cada cambio se escribe en su token del código (un paso de deshacer) y carga | — |
| Abrir el piano roll en su ventana | Lo saca a una terminal nueva ([roll] terminal o, si no, [editor] terminal), unida a esta por un socket privado; edita el mismo texto que el editor | — |
| Volver a meter el piano roll en la principal | Cierra su ventana y lo enseña aquí | — |
| Espectro | Abre el espectro estéreo del master en una terminal nueva ([editor] terminal), unida a esta por un socket privado: la frecuencia en vertical y la posición estéreo de cada banda en horizontal (m cambia al modo espejo); cerrada no cuesta nada | — |
| Cerrar la ventana del espectro | Cierra la ventana del espectro estéreo; el motor deja de copiar el master en estéreo y no se calcula nada | — |
| Rellenar un hueco desde la vista de ocupación | Cursor en la vista de ocupación: ←→ paso, ↑↓ pista, Tab el hueco siguiente, Enter pone en ese silencio un golpe de la pista (el anterior, cambiable) escrito en su token del código y carga, Esc sale; un paso de deshacer | — |
| Sugerir rellenos de huecos | Hasta 4 huecos de la página que se ve en la vista de ocupación y qué golpe de qué pista los rellenaría (que alterne con las de al lado, sin choque de frecuencia con ellas si hay análisis, y con sitio); solo texto, no escribe nada | — |
| Congelar la pista seleccionada | Renderiza la pista tras sus efectos a congelado/<pista>.wav y la cambia por ese WAV (frozen() al final del script): ahorra CPU; el resto del texto no se toca y Ctrl-Z la devuelve | — |
| Descongelar la pista seleccionada | Quita su frozen() del script: vuelve a sonar desde el script, como antes de congelarla (el WAV se queda) | — |
| Explorador de samples | Los WAV de la carpeta de muestras: filtra, ↑↓ preescucha (sin tocar las pistas), Enter inserta sample("...") | — |
| Remuestrear la pista seleccionada | Abre «remuestrear pista »: graba su salida (render offline) como un WAV nuevo en la carpeta de samples | — |
| Guardar la selección como bloque | Abre «bloque » para escribir nombre, etiquetas y `-- descripción`; va a la biblioteca global | — |
| Insertar un bloque | Lista filtrable (nombre, etiquetas, descripción) con vista previa; Tab salta entre sus campos `${...}` | — |
| Actualizar un bloque con la selección | Elige un bloque y sustituye su texto por la selección (conserva nombre, descripción y etiquetas); Enter dos veces | — |
| Borrar un bloque | Elige un bloque y borra su archivo; Enter dos veces | — |
| Guardar en una ranura (1-9) | Guarda la selección (o la línea del cursor) en la ranura del número que se pulse, como los registros de vim | — |
| Pegar una ranura (1-9) | Pega la ranura del número que se pulse; las líneas enteras van encima de la del cursor | — |
| Saltar a la sección siguiente | Con arrange(): la entrada siguiente de la línea de tiempo empieza en el compás siguiente | ] (modo tocar) |
| Saltar a la sección anterior | Con arrange(): la entrada anterior de la línea de tiempo empieza en el compás siguiente | [ (modo tocar) |
| Saltar a una sección | Abre «seccion » para escribir su nombre: su primera entrada en la línea de tiempo empieza en el compás siguiente | — |
| Repetir la sección | La sección que suena se repite en vez de pasar a la siguiente; otra vez, vuelve a la línea de tiempo | l (modo tocar) |
| Volver a la línea de tiempo | Deja de repetir la sección: al acabar, sigue la siguiente | — |
| Resaltado en vivo | Enciende o apaga el resaltado en el código de los pasos que suenan (al arrancar, el de [resaltado] activo) | — |
| Alternar variante A/B | Con variant(): pasa a la otra variante; entra entera al empezar el compás siguiente (con secciones, por la misma sección y compás) | v (modo tocar) |
| Versiones | El historial del script (una versión por carga buena): lista con fecha y vista previa; Enter la restaura en el editor sin guardar (Ctrl-Z lo deshace) | — |
| Choques de frecuencia | Renderiza offline cada pista en solo (un ciclo entero de la canción) y muestra en qué bandas se pisan: tabla pareja × banda con su puntuación (0 a 1), un resumen y el EQ sugerido para la que cede; Enter lo propone y Enter otra vez lo inserta en el script sin guardar; no toca lo que suena | — |
| Solapes de frecuencia en vivo | Enseña o quita, en la pestaña «choques», la matriz pista × banda (30 tercios de octava) de lo que suena en los últimos segundos, con los choques resaltados y la lista por gravedad (↑↓ o un clic eligen uno); solo cuesta mientras se ve | — |
| Abrir el editor en su ventana | Saca el editor a una terminal nueva ([editor] terminal en config.toml) con su texto, cursor e historial de deshacer; con el editor ya fuera, lo vuelve a abrir si no está conectado | — |
| Volver a meter el editor en la principal | Con el editor en su ventana: lo cierra y vuelve a la principal con su texto, cursor e historial de deshacer (sin guardar) | — |
| Dispositivos | Panel de dispositivos: audio de salida, MIDI de entrada y de salida con el que está en uso marcado; ↑↓ elegir, ←→/Tab lista, Enter usar (se guarda en [dispositivos] de config.toml), r refrescar, Esc | — |
| Refrescar los dispositivos | Vuelve a leer las listas de dispositivos (no se sondean solas); si el puerto MIDI en uso ya no está, vuelve al virtual | — |
| Abrir el panel de dispositivos en su ventana | El panel de dispositivos en una terminal nueva ([dispositivos] terminal, o [editor] terminal, en config.toml); si no se puede lanzar, se abre aquí | — |
| Volver a meter el panel de dispositivos en la principal | Con el panel de dispositivos en su ventana: la cierra y lo abre aquí | — |
| Modo vim | Enciende o apaga el modo vim del editor en esta sesión (el de siempre, `[editor] modo`) | — |
| Foco: código | Lleva el foco a el editor de código (el modo editar); Esc vuelve | Alt-1 |
| Foco: sample | Lleva el foco a la forma de onda del sample (el modo tocar); Esc vuelve | Alt-2 |
| Foco: tracker | Lleva el foco a el tracker (o el piano roll, si está abierto) con su cursor; Esc vuelve | Alt-3 |
| Foco: mezcla | Lleva el foco a el mezclador: ←→ pista, m mute, s solo; Esc vuelve | Alt-4 |
| Foco: efectos | Lleva el foco a los efectos por pista: ←→ pista; Esc vuelve | Alt-5 |
| Foco: lanes | Lleva el foco a las lanes de la pista con el primer punto elegido; Esc vuelve | Alt-6 |
| Foco: scope | Lleva el foco a el scope del master; Esc vuelve | Alt-7 |
| Foco: espectro | Lleva el foco a el espectro del master; Esc vuelve | Alt-8 |
| Foco: ocupación | Lleva el foco a la vista de ocupación con su cursor; Esc vuelve | Alt-9 |
| Foco: archivos | Lleva el foco a el explorador de archivos (si no se veía, aparece); Esc vuelve | Alt-0 |
| Explorador de archivos | Muestra o esconde el árbol de la carpeta del proyecto a la izquierda; en una terminal estrecha, lo abre encima | Alt-E |
| Añadir sample al proyecto | Copia el sample (o la carpeta, o lo marcado con m) elegido en el explorador a samples/ junto al script, sin tocar el original; con un solo sample escribe su sample("...") en el cursor. Con el foco en el explorador, a; también arrastrándolo al editor | — |
| Referenciar sample sin copiar | Escribe sample("...") del sample elegido en el explorador con la ruta que lo encuentra, sin copiarlo (si está fuera del proyecto, el proyecto deja de poder moverse entero). Con el foco en el explorador, A | — |
| Recoger los samples en el proyecto | Copia a samples/ los samples que usa el script desde fuera del proyecto y cambia su ruta en el código, en un paso de deshacer (para proyectos de antes) | — |
| Refrescar el explorador | Vuelve a leer las carpetas abiertas del explorador de archivos (las cerradas se leen al abrirlas); con el foco en él, R | — |
| Editor más alto | Una fila más para el editor de abajo (o el flotante); el sonido se aprieta. También arrastrando su borde de arriba | Ctrl-Alt-↑ |
| Editor más bajo | Una fila menos para el editor de abajo (o el flotante) | Ctrl-Alt-↓ |
| Más ancho | El editor flotante, si flota; si no, el explorador de archivos: dos columnas más | Ctrl-Alt-→ |
| Menos ancho | El editor flotante, si flota; si no, el explorador de archivos: dos columnas menos | Ctrl-Alt-← |
| Maximizar el editor | El editor ocupa todo el centro (los paneles del sonido no se ven; el audio sigue); otra vez lo devuelve a su sitio | Alt-Z |
| Editor flotante | El editor flota encima de los paneles (que se siguen viendo detrás); se mueve arrastrando su título y cambia de tamaño por sus bordes de abajo y de la derecha; otra vez lo devuelve abajo. No es la ventana aparte (`--split`) | Alt-W |
| Mover el flotante arriba | Una fila arriba | Alt-Shift-↑ |
| Mover el flotante abajo | Una fila abajo | Alt-Shift-↓ |
| Mover el flotante a la izquierda | Dos columnas a la izquierda | Alt-Shift-← |
| Mover el flotante a la derecha | Dos columnas a la derecha | Alt-Shift-→ |
| Onda: puntos o barras | Dibuja la onda de los samples con puntos Braille o con barras de bloques en esta sesión (la de siempre, `[interfaz] onda`) | — |
| Tema | Elige el tema de toda la interfaz en una lista: se ve al moverse, Enter lo deja y lo guarda en `[tema] nombre` de config.toml, Esc vuelve al de antes | — |
| Paleta del editor: la siguiente | Los colores de sintaxis del editor con la paleta siguiente (la del tema, oscura, clara, contraste, catppuccin-latte, catppuccin-frappe, darkvoid) en esta sesión, sin reiniciar (la de siempre, `[editor] paleta`) | — |
| Espectro: otro dibujo | El espectro del master en relleno, en línea, en barras o como espectrograma, por turno, en esta sesión (el de siempre, `[interfaz] espectro`) | — |
| Scope y espectro del master | Enseña o quita el scope y el espectro del master como pestañas; apagados no cuestan nada (ni el motor copia, ni se calcula la FFT) | Alt-M |
| Menús | Abre la barra de menús: ←→ menú, ↑↓ entrada, Enter ejecuta, la letra subrayada abre su menú | F10 |
| Qué sabe hacer esta terminal | Dice si hay truecolor, Unicode, teclas al soltar y ratón, y dónde está la configuración | — |
| Salir | Sale (pide confirmación si hay cambios sin guardar) | Ctrl-Q |
| Snippet: `amen`, `fill`, `ghost`, `intro`, `euclid`, `melodia`, `polirritmo`, `barrido`, `groove`, `instrumento`, `duraciones`, `corte-melodia`, `bombo-bend`, `warp`, `lane-barrido`, `lane-pan`, `viz-espectro`, `viz-pista` | Inserta el snippet en el cursor (ver «Snippets» en la sección 4) | — |

<!-- paleta:fin -->

### Autocompletado

Mientras escribes, junto al cursor sale una lista con lo que puede ir ahí,
filtrada por lo que llevas escrito, con la firma y la descripción de la
opción elegida. F4 la abre aunque no hayas escrito nada.

| Tecla | Qué hace |
| --- | --- |
| ↑ ↓ | Elegir opción |
| Tab | Aceptar |
| Enter | Aceptar, solo si has elegido con ↑ ↓; si no, cierra la lista y es un salto de línea normal |
| Esc | Cerrar (con la lista abierta, Esc solo la cierra: no entra en modo tocar) |
| Tab (tras aceptar una función o un snippet) | Saltar al siguiente campo y, tras el último, al final |

Qué ofrece según dónde esté el cursor:

| Dónde | Opciones |
| --- | --- |
| Inicio de línea | Funciones globales (`bpm`, `sample`, `track`), snippets (`amen`, `fill`, `ghost`, `intro`, `euclid`, `melodia`, `polirritmo`, `barrido`, `groove`), bloques de tu biblioteca (ver «Biblioteca de bloques»), variables locales y palabras clave de Lua |
| Tras `:` | Los métodos del objeto: de sample, de cortes, de pista o del compás de `every` (si no se sabe qué es, todos) |
| Dentro de `fx("...")` | Los efectos; dentro de la tabla, sus parámetros, y en `type = "..."` sus valores |
| Dentro de `cortes:fx("...")` | Primero las etiquetas de corte (también dentro de una lista `{ "...", 3 }`), luego los efectos y luego los parámetros de su tabla |
| Dentro de `sample("...")` | Los WAV de la carpeta de muestras (la del proyecto o la del script) |
| Dentro de `track("...")` | Las pistas ya definidas en el script |
| Dentro de `chance(p, "...")` | Los efectos de `chance` |
| Dentro de `steps("...")` | Las etiquetas de corte, al escribir un paso que empieza por letra (nada tras un número o en un sufijo) |
| Otras cadenas y comentarios | Nada |

Al aceptar una función se inserta con sus parámetros de ejemplo y el
primero queda marcado: lo que escribas lo sustituye. Por ejemplo, tras
`track("drums"):f` y Tab queda
`fx("filter", { type = "lowpass", cutoff = 3000 })` con `filter` marcado;
Tab pasa a `lowpass`, luego a `3000` y luego al final de la línea. Si
sobre `filter` escribes otro efecto y lo aceptas (por ejemplo `b` y Tab
para `bitcrush`), la tabla se rehace con los parámetros del nuevo
(`{ bits = 6, downsample = 2 }`) y queda marcado el primero. Los
parámetros que tienen los dos efectos conservan su valor (de `lowpass` a
`highpass`, `cutoff` y `q` siguen igual) y solo los nuevos salen con su
valor por defecto; lo mismo al
elegir otro efecto con F4 dentro de un `fx("...", { ... })` ya escrito.
Un efecto escrito entero deja la lista abierta para poder aceptarlo así. Los
snippets funcionan igual, en varias líneas (las nuevas llevan la sangría de
la actual); están en la sección 4 y también en la paleta. Aceptar algo se
deshace de una vez con Ctrl-Z. Las
funciones, efectos y parámetros salen del mismo registro que la sección 4
de esta guía.

### Editar los efectos de un paso desde el tracker

«Editar los efectos de un paso en el tracker» (paleta, F1) pone un cursor
en el tracker, en la pista seleccionada y el paso que suena: ↑↓ cambian de
paso y ←→ de pista. **Enter** abre la línea de órdenes con los efectos que
tiene el paso (`efectos lp=800,q=4 crush=6`): se cambian, se añaden o se
borran y Enter los escribe; cada efecto va como dentro de sus llaves y
separado por espacios, o con las llaves (`{lp=800}{crush=6}`); vacía, los
quita. **Supr** quita los efectos del paso. **Esc** sale.

Con el ratón, un clic en una celda del tracker pone ahí el cursor (sin
pasar por la paleta) y otro clic en la misma celda hace lo de Enter; la
rueda lo sube y lo baja. Un clic en el nombre de una columna elige esa
pista, y el clic derecho en él le pone o le quita el mute en vivo.

El cambio se escribe en el código, en el token de ese paso de su
`steps("...")` (solo cambian sus caracteres: `2` pasa a ser
`2{lp=800,q=4}{crush=6}`; los sufijos y lo demás del texto se quedan
como estaban), es un solo paso de deshacer (Ctrl-Z) y se carga como con
Ctrl-L: entra en el compás siguiente. Una errata no toca el texto (la
línea de estado dice por qué). No se puede editar desde aquí un paso que
no está escrito tal cual (sale de `euclid`, `rotate`, `chance`, una cadena
hecha a trozos...), un silencio, una pista de instrumento o de granos, ni
nada si el texto ya no es el cargado (carga antes). Con `every`, se edita
la vuelta que se ve (si sale de un `c:steps("...")`, ese texto). Con el
editor en su ventana, se edita desde la principal y el cambio llega al
editor como un solo paso de deshacer.

> **Usado en el tutorial:** [paso 6, Efectos en un solo corte](PRIMERA-CANCION.md#paso-6-efectos-en-un-solo-corte).

### Modo tocar (Esc)

| Teclas | Cortes de la pista seleccionada |
| --- | --- |
| 1 2 3 4 5 6 7 8 9 0 | cortes 1 a 10 |
| q w e r t y u i | cortes 11 a 18 |
| ← → | recorre los cortes de la pista (sin sonar) |
| espacio | preescucha el corte seleccionado |
| , . | adelanta o retrasa el inicio del corte seleccionado 5 ms |
| < > | lo mismo, de 1 en 1 ms |
| n | parte el corte seleccionado en su mitad (un corte nuevo) |
| Supr, Retroceso | quita el corte seleccionado (el anterior se alarga) |
| + - | acerca o aleja la vista del sample (zoom) |
| Shift-← Shift-→ | con zoom, desplaza la vista |
| m | mute de la pista seleccionada (en vivo, sin esperar al compás) |
| s | solo de la pista seleccionada (en vivo) |
| [ ] | con `arrange()`: salta a la sección anterior o siguiente de la línea de tiempo (en el compás siguiente) |
| l | con `arrange()`: repite la sección que suena; otra vez, vuelve a la línea de tiempo |
| v | con `variant()`: pasa a la otra variante, A o B (en el compás siguiente) |

El corte suena al instante (no espera al compás), con el volumen, los
efectos, la forma del corte (`cortes:set`) y el grupo de choke de la
pista, y corta lo que sonaba en ella. El texto no se toca.

**En una pista con instrumento** (`sample:instrument()`), las mismas teclas
tocan notas: `1` es la raíz y cada tecla, un semitono más (`2` un
semitono, `8` una quinta, `q` una séptima menor...). La nota arranca su
envolvente al pulsar y hace el release al soltar, sin cortar las que
suenan (con el robo de voces de siempre). Saber cuándo se suelta una tecla
depende de la terminal: si admite el protocolo de teclado de kitty (kitty,
foot, WezTerm, Ghostty), la nota dura hasta que la sueltas; si no (tmux y
la mayoría), suena mientras llegan las repeticiones de la tecla
mantenida y se suelta cuando dejan de llegar (unos 0,7 s tras una
pulsación corta, 0,15 s tras la última repetición). Volver al editor o
cambiar de pista suelta las notas de los pads. Una pista con un
sintetizador (`synth("acid")`) se toca igual, desde su raíz; el acid es
monofónico, así que una tecla nueva vuelve a empezar la nota que suena.

**En una pista con granos** (`pista:grains()`, `pista:freeze()`), cada tecla
abre una nube de granos que dura mientras la mantienes (se suelta como las
notas de un instrumento: con el aviso de la terminal o cuando dejan de llegar
las repeticiones) y no tiene que sonar la canción. La tecla elige:

- **con varios cortes, el corte** de donde salen los granos (`2` es el corte
  2, como el número de un paso);
- **con un solo corte** (lo normal en una textura, `slice(1)`), **el pitch**:
  `1` deja la nube como es y cada tecla sube un semitono (`2` uno, `8` una
  quinta, `e` una octava). Por MIDI, la nota menos la nota base (36), también
  hacia abajo.

El resto (tamaño, densidad, posición, `jitter`, `spread`...) es lo que diga
el script, y lo que cambies entra al compás como siempre, aunque la tecla
siga apretada. Hay una nube por pista: la última tecla manda, y soltar la
otra no la corta. El azar sale de `seed`, así que tocar lo mismo suena igual
(cada pulsación, un poco distinta de la anterior). Con la velocidad MIDI como
volumen. «Grabar lo tocado» las apunta como `agudo _ _` (el corte y lo que
duró). Una pista sin granos sigue tocando el corte tal cual.

La **preescucha** (espacio, un clic sobre el corte en la onda, o
«Preescuchar el corte seleccionado» en la paleta) toca el corte en una voz aparte: no corta lo que suena en las
pistas, no pasa por su volumen, efectos ni mute, suena también con el
secuenciador parado y no toca el script. Sirve para buscar el corte que
quieres (y etiquetarlo o ajustarlo, ver más abajo).

**Dónde se guarda lo que editas en la onda.** En el código. Mover,
redimensionar, partir, unir o etiquetar un corte desde la vista del sample
reescribe la llamada que corta el sample: `sample("amen.wav"):slice(8)`
pasa a `sample("amen.wav"):slice({ {0, 110.5}, {110.5, 230}, ... })`, con el
inicio y el final de cada corte en ms (y su nombre, si lo tiene: `{0, 110.5,
"kick"}`). La primera vez lo avisa («slice(8) pasa a cortes explícitos en el
código»). Es un paso de deshacer, como lo que escriben el tracker o el piano
roll: Ctrl-Z vuelve a `slice(8)`. Entra al cargar, en el compás siguiente, y
**se guarda con Ctrl-S**, con el script: al cerrar y abrir (el `.lua` o el
proyecto) los cortes siguen igual. Lo que un proyecto antiguo guardaba de esos
cortes (`corte =`, `partir =`, `unir =`, `etiqueta =`) pasa al código con la
primera edición y deja de guardarse en el proyecto al guardar: una sola fuente
de verdad.

- Si el texto ha cambiado desde la última carga, primero carga (Ctrl-S): la
  posición de la llamada es la del texto cargado.
- Si la llamada no está escrita tal cual (`slice(n)` con una variable, una
  tabla que sale de una función), el cambio **no se puede guardar en el
  código** y el mensaje lo dice, con por qué y cómo pasarlo a literal
  (escribe `slice(8)` o la tabla dentro de la llamada). Con el detector, el
  cambio se aplica igual, como antes (en memoria o en el proyecto abierto); con
  una tabla generada, no se cambia.
- Si al releer no da esos cortes (un `:move()` o un `:add()` después de
  `slice()` los cambia) o cambiaría los de otra pista, se deshace y lo dice.
- Cuando un cambio no se fija o no se puede guardar, además del mensaje, el
  motivo se queda en el borde de abajo del panel del sample, con `⚠`, hasta
  el siguiente cambio que se fija o la siguiente carga: el corte vuelve a su
  sitio, pero no en silencio.

**Cada corte tiene su inicio y su final.** Mover el borde de un corte no
toca a sus vecinos: si acortas el 1, el 2 sigue donde estaba y queda un
hueco; si alargas el 1 más allá del inicio del 2, se solapan. Un corte dura
al menos 1,2 ms al editarlo (1 ms en el código) y no sale del sample. En la
onda, los huecos se ven apagados, los solapes con el color de los avisos, los
finales sueltos con `]` en la fila de los números, y el título dice cuántos
hay («1 hueco · 1 solape») y el inicio y el final del corte elegido.

**Con el ratón**, en la vista del sample (en los dos modos y en la ventana
principal con el editor fuera):

| Qué | Cómo |
| --- | --- |
| Mover el inicio de un corte | arrastra su marca (pulsando en ella o a su derecha) |
| Mover el final de un corte | arrastra su final: en la columna a la izquierda de la marca del siguiente, o su `]` |
| Mover el corte entero | arrastra desde dentro del corte, lejos de sus bordes |
| Mover la marca con los vecinos (lo de antes) | Alt o Ctrl y arrastra: el anterior acaba donde empieza este |
| Elegir un corte y oírlo | clic sin arrastrar |
| Poner un corte | clic derecho en la onda (en un hueco, llega hasta el siguiente corte) |
| Quitar un corte | clic derecho en su marca (el anterior se alarga hasta donde acababa) |

Shift no sirve de modificador: la terminal lo usa para seleccionar texto.
Mientras arrastras solo cambia la vista (el mensaje dice dónde va y si ha
llegado a un tope); al soltar se escribe en el código, sin sonar. Va de
columna en columna; para afinar, el zoom o las teclas.

**Con las teclas**, en el modo tocar: `,` `.` mueven 5 ms y `<` `>` 1 ms lo
que elija `b` del corte seleccionado: el inicio (al empezar), el final, el
corte entero o la marca compartida con los vecinos (como Alt con el ratón).
`b` va pasando por los cuatro y el mensaje dice cuál toca; también está en la
paleta, «Cambiar qué mueven las teclas del corte». Mover no suena: para oírlo,
su tecla, espacio o un clic en la onda. Con un tope, se queda ahí y lo dice
(«tope: el corte 1», «tope: el final del sample»). En Lua, lo mismo es
`cortes:move(i, ms [, fin])`.

**Crear y quitar cortes.** `n` parte el corte seleccionado en su mitad y
Supr (o Retroceso) lo quita: el anterior se alarga hasta donde acababa. Con
el ratón, el clic derecho (ver arriba). Los cortes siguientes se corren un
número (y los `steps` que los nombran por número tocan otro: por etiqueta no
cambia). El corte 1 no se puede quitar. Los añadidos en el script con
`cortes:add` se cambian en el script. «Quitar el ajuste del corte» solo
quita los ajustes de un proyecto antiguo (los cortes escritos en el código se
cambian en el código).

**Zoom de la vista del sample.** `+` acerca la vista (cada vez, la mitad
del sample) alrededor del corte seleccionado, y `-` la aleja hasta verlo
entero; la vista sigue al corte que eliges con ← →. Con el ratón, la rueda
sobre la onda acerca y aleja alrededor de donde apuntas y deja la vista
ahí; Shift y la rueda (o la rueda horizontal) y Shift-← → la desplazan. El
título del panel dice el zoom y los ms que se ven (`zoom ×8 120-245 ms`).
Con zoom, arrastrar una marca o poner un corte con el clic derecho tiene
mucha más precisión (hasta unos 6 ms en todo el ancho). Solo en la pista
seleccionada: las otras se ven enteras. También en la paleta: «Acercar la
vista del sample», «Alejar…» y «Ver el sample entero».

**Grabar lo tocado.** «Grabar lo tocado» (paleta) deja escrita la orden
`grabar 1`; cambia el número por los compases que quieras (Enter). La
grabación empieza al principio del compás siguiente (la cabecera
dice `● REC drums: al compás` y luego `● REC drums 1/2`) y registra los
cortes que disparas en la pista seleccionada, con las teclas del modo
tocar o por MIDI, cada uno en el paso más cercano (un golpe hasta medio
paso antes del compás cuenta como el primero; dos en el mismo paso, el
último). Al acabar escribe en el cursor del editor `steps("...")` con lo
tocado: cada corte por su etiqueta o su número, con `@volumen` si no fue a
tope (la velocidad MIDI), agrupado por tiempos. Con más de 16 pasos (dos
compases, o otro compás), escribe `length(32):steps("...")`. Se deshace con
un Ctrl-Z. «Grabar lo tocado» otra vez para antes y escribe lo que haya;
parar el secuenciador la cancela. Pon el cursor detrás de
`track("drums"):` antes de grabar y Ctrl-S lo carga.

«Partir el corte seleccionado» y «Unir el corte seleccionado con el
anterior» (paleta) añaden un corte en la mitad del seleccionado o quitan
su marca. Se guardan en el proyecto (`partir`, `unir`) y las etiquetas y
ajustes de los cortes siguientes se corren con ellos. En Lua,
`cortes:add(ms)` y `cortes:remove(i)`.

`m` y `s` (o «Mute de la pista» y «Solo de la pista» en la paleta) son el
mute y el solo en vivo: entran ya, con un fundido de 5 ms para que no
haya clic, y las voces siguen su curso (al quitar el mute suena por donde
iba). Se suman a `:mute()` y `:solo()` del script, que entran al compás.
Mientras alguna pista está en solo, solo suenan las que lo están; un mute
gana a un solo. El tracker marca la pista con `M` o `S` y atenúa las que
no se oyen; el panel de efectos pone `MUTE`, `SOLO` o «(solo de otra)».
Sobreviven a las recargas (van por el nombre de la pista).

> **Usado en el tutorial:** [paso 2, Abrir un proyecto nuevo](PRIMERA-CANCION.md#paso-2-abrir-un-proyecto-nuevo) · [paso 8, Abrir un instrumento](PRIMERA-CANCION.md#paso-8-abrir-un-instrumento) · [paso 9, Líneas melódicas](PRIMERA-CANCION.md#paso-9-líneas-melódicas).

### Línea de órdenes (F2)

Enter ejecuta y Esc cancela. Las rutas son relativas a la carpeta del
proyecto o, si no hay, a la del script.

| Orden | Qué hace |
| --- | --- |
| `exportar [archivo.wav] [compases] [metronomo] [24bits\|32f] [dither]` | Renderiza la mezcla a WAV. Por defecto `<script>-mezcla.wav` y la canción entera (con `arrange()`, la línea de tiempo hasta 256 compases; si no, el ciclo de `every`/`chance`, al menos 4 compases). Con `metronomo`, lleva el clic; si no, nunca. En 16 bits salvo `24bits` o `32f` (coma flotante); `dither` añade ruido TPDF antes de redondear |
| `guardar [proyecto.sampler]` | Guarda el script y el proyecto |
| `abrir proyecto.sampler` | Abre un proyecto (`abrir!` descarta los cambios sin guardar) |
| `muestras [carpeta]` | Cambia la carpeta de los samples (sin argumento, dice cuál es) |
| `bpm N` | Cambia la línea `bpm(...)` del script por `bpm(N)` (o la añade al principio), sin guardar |
| `etiquetar corte [nombre]` | Pone una etiqueta a un corte de la pista seleccionada (sin nombre, la quita). Se guarda en el proyecto abierto y se recarga |
| `grabar [N]` | Graba N compases (1 por defecto) de lo que tocas en la pista seleccionada, desde el compás siguiente, y lo escribe como `steps("...")` en el cursor (ver «Modo tocar») |
| `remuestrear [pista\|master] [compases] [archivo.wav]` | Graba por render offline la salida de la pista (por defecto la seleccionada, en solo) o del master como un WAV en la carpeta de samples (`<pista>-remuestreo.wav`; con `!`, sustituye uno que ya exista). Sin compases, lo que tarda en repetirse |
| `seccion nombre` | Con `arrange()`: salta a la primera entrada de esa sección en la línea de tiempo, en el compás siguiente (y sigue desde ahí) |
| `linea N` | Lleva el cursor al principio de la línea N (más allá del final, a la última). Es lo que abre Alt-G |
| `buscar texto` | Busca el texto tal cual (sin mayúsculas, no las distingue), resalta todas las veces que sale y va a la primera desde el cursor; sin texto, quita el resaltado. Es lo que abre Ctrl-F; F6 y F7, la siguiente y la anterior |
| `bloque nombre [etiquetas] [-- descripción]` | Guarda el texto seleccionado como bloque en la biblioteca global (`bloque-proyecto`: en la del proyecto; con `!`, sustituye uno que se llame igual). Ver «Biblioteca de bloques» |

### Biblioteca de bloques

Los bloques son trozos de script tuyos que guardas para reutilizar: una
pista de ghost notes que te gusta, una cadena de efectos, un fill... Se
insertan **como texto** en el editor, igual que los snippets: el script
nunca carga ni enlaza otros archivos, así que si luego cambias o borras el
bloque, las canciones donde lo pegaste no cambian.

Viven en dos carpetas, como archivos `.lua`:

- **Global**, para todos los proyectos: `~/.config/sampler/blocks/` (o
  `$XDG_CONFIG_HOME/sampler/blocks/`). Se crea sola al abrir la interfaz.
- **Del proyecto**: `blocks/` junto al proyecto (o junto al script si no
  hay proyecto). Se crea al guardar el primer bloque en ella. Si un bloque
  del proyecto se llama como uno global, se usa el del proyecto.

Cada archivo empieza con una cabecera de comentarios; lo demás es el
texto del bloque. Los `${...}` son campos: al insertarlo, el primero queda
marcado y Tab salta al siguiente, como en los snippets.

```text
-- nombre: fantasma
-- descripción: Ghost notes suaves en contratiempos
-- etiquetas: ghost, hats

track("${ghost}", amen:slice_at(${3}))
  :steps(". x@0.2 . .  . x@0.2 . .  . x@0.2 . .  . . x@0.2 .")
  :chance(${0.4}, "mute")
```

Sin `nombre`, el bloque se llama como el archivo. Los nombres llevan
letras, números y `_`, y empiezan por letra (así se pueden escribir en el
autocompletado). Puedes escribirlos o editarlos con cualquier editor: la
interfaz relee las carpetas cada medio segundo. Un archivo que no se puede
leer (nombre no válido, vacío, repetido) se avisa al abrir la lista y no
impide usar los demás.

Desde la paleta (F1):

| Acción | Qué hace |
| --- | --- |
| Guardar la selección como bloque | Abre la línea de órdenes con `bloque `: escribe el nombre, las etiquetas y, tras `--`, la descripción. Ejemplo: `bloque fantasma ghost hats -- Ghost notes suaves`. Se guarda sin la sangría común de las líneas. Para la carpeta del proyecto, cambia la orden a `bloque-proyecto`; para sustituir uno que ya existe, `bloque!` |
| Insertar un bloque | Lista de bloques con su carpeta y sus etiquetas; escribe para filtrar por nombre, `#etiqueta` o palabras de la descripción. Abajo, la descripción y el texto del elegido. Enter lo inserta |
| Actualizar un bloque con la selección | Elige un bloque y su texto pasa a ser el seleccionado (conserva nombre, descripción y etiquetas). Pide un segundo Enter |
| Borrar un bloque | Borra su archivo. Pide un segundo Enter. Si era del proyecto y tapaba a uno global, vuelve a verse el global |

Los bloques salen también en el **autocompletado**, al inicio de línea,
junto a los snippets (con el tipo «bloque»). Para crear campos desde el
editor, escribe `${valor}` en el texto antes de guardarlo como bloque.

Si pegas un bloque con Lua no válido, no se rompe nada: al cargar sale el
error de siempre en el editor y sigue sonando lo anterior.

#### Ranuras rápidas (1-9)

Para mover trozos al vuelo sin ponerles nombre, como los registros de vim:

- «Guardar en una ranura (1-9)» y luego un número guarda la selección o,
  sin selección, la línea del cursor entera.
- «Pegar una ranura (1-9)» y luego un número la pega. Las líneas enteras
  van encima de la línea del cursor (como `P` en vim); un trozo, en el
  cursor. Se deshace con un Ctrl-Z.

Mientras espera el número se ve lo que hay en cada ranura; cualquier otra
tecla cancela. Las ranuras se guardan de una sesión a otra en
`~/.config/sampler/ranuras/` (`1.txt` a `9.txt`, texto tal cual: también
se pueden editar a mano). Para guardar algo con nombre y etiquetas, hazlo
bloque. Con F1 Enter se repite la última
acción de la paleta, así que pegar otra vez es F1, Enter y el número.

### Historial de versiones

Cada vez que una carga sale bien (Ctrl-S, Ctrl-L, recargar del disco), el
texto se guarda como una versión con su fecha en
`~/.local/state/sampler/historial/<script>-<id>/` (o `$XDG_STATE_HOME`),
fuera del proyecto y de git. Si el texto es igual que la última versión,
no se repite; las cargas con errores no cuentan. Se guardan como mucho 200
versiones y 20 MB por script: al pasarse, se borran las más antiguas.

«Versiones» en la paleta abre la lista, de la más nueva a la más antigua,
con la fecha (UTC), cuánto hace, sus líneas y la vista previa del texto;
escribir filtra por la fecha o por el texto. Enter la restaura: la pone en
el editor como un cambio más (Ctrl-Z lo deshace entero) y no toca el
archivo hasta que guardes. Si el disco falla (sin sitio, sin permisos), se
avisa en la línea de estado y todo lo demás sigue igual.

> **Usado en el tutorial:** [paso 13, Guardar, versiones y exportar](PRIMERA-CANCION.md#paso-13-guardar-versiones-y-exportar).

### Temas

Un tema cambia los colores de todo el programa a la vez (la ventana
principal, el editor y las ventanas aparte). Hay cuatro: `darkvoid` (el de
por defecto: grises sobre `#1c1c1c` con un verde neón de acento),
`sampler` (el aspecto de siempre, con los colores de la terminal),
`catppuccin-latte` (claro) y `catppuccin-frappe` (oscuro).

- **Probarlos**: Ver › «Tema» (o «Tema» en la paleta). Cada tema se ve al
  moverse por la lista; Enter lo deja y lo guarda en `config.toml`
  (reescribe solo la línea `nombre` de `[tema]`, con sus comentarios), Esc
  vuelve al de antes.
- **Fijarlo**: en `config.toml`,

```toml
[tema]
nombre = "catppuccin-frappe"
fondo = "terminal"   # deja el fondo de la terminal (y su transparencia)
realce = true        # aproximación del brillo de darkvoid
```

- **Retocarlo**: `[colores]` cambia un rol suelto sobre el tema (la tabla de
  roles, abajo); `[editor] paleta` fija otra paleta del editor sobre el tema
  (por defecto, `"tema"`: la del tema).

El fondo del tema se pinta en toda la pantalla; con `fondo = "terminal"` no
se pinta nada (con un tema claro se avisa). `realce` es solo una
aproximación del «glow» de darkvoid: una terminal no dibuja halos, así que
las palabras clave, las funciones, los nombres y los operadores se aclaran y
van en negrita. Las ventanas aparte cambian de tema con la principal; una de
una versión anterior se queda con el suyo. Los roles, el contraste medido de
cada tema y cómo añadir uno: [TEMAS.md](TEMAS.md).

Créditos: darkvoid (<https://github.com/darkvoid-theme/darkvoid.nvim>, MIT,
© 2024 aliqyanabid) y Catppuccin (<https://github.com/catppuccin/catppuccin>,
MIT, © Catppuccin); solo sus valores de color. Ver
[CREDITOS.md](../CREDITOS.md).

### Configuración: teclas y colores

`~/.config/sampler/config.toml` (o `$XDG_CONFIG_HOME/sampler/config.toml`)
cambia los atajos y los colores. Si falta o está roto, la interfaz usa los
de siempre y lo dice al arrancar; lo que no entiende lo avisa y lo ignora.

```toml
[teclas]
guardar = "alt-s"            # una tecla
marcha = ["ctrl-space", "f8"]    # o varias
paleta = "ctrl-p"            # además de F1

[colores]
acento = "#ff8700"           # nombre, #rrggbb o número de la paleta de 256
sonando = 22
```

La sección `[editor]` tiene `terminal`, el comando que abre el editor en
su ventana con `--split` (ver «El editor en su propia ventana»), `raton`
(`true` por defecto), `modo` (`"clasico"` o `"vim"`), `salir_insert` (las
dos teclas que salen de Insert en vim, `"jk"` por defecto; ver «Editor») y
las de la rueda, el margen y las barras (en la tabla de abajo).

Las teclas son `ctrl-`, `alt-` y/o `shift-` con una letra, un número o
`space` (también `espacio`), `f1` a `f12` o `esc`. Una letra o un espacio
solos no valen (escribirían texto). `shift-` solo cuenta si la terminal
distingue la tecla con Shift (ver «Arrancar desde un compás: el cue»); una
tecla sin `shift-` vale también con Shift si ninguna otra lo pide. F1 abre siempre la
paleta, aunque se le dé otra tecla: así ninguna configuración la deja
fuera de alcance. Si una tecla va a dos acciones, se avisa y se queda con
la primera; si la tecla de siempre de una acción la coge otra, esa acción
se queda con las demás que tenga. La paleta y la línea de ayuda enseñan
las teclas que hay. Los colores `#rrggbb` se ven tal cual en una terminal
con truecolor (`COLORTERM=truecolor`); si no, como el más parecido de la
paleta de 256.

<!-- config:inicio (generado desde tui/src/config.rs) -->

| En `[teclas]` | Acción | Por defecto |
| --- | --- | --- |
| `paleta` | Abrir la paleta de comandos (F1 la abre siempre) | `f1` |
| `tema` | Tema | — |
| `guardar` | Guardar y cargar | `ctrl-s` |
| `cargar` | Cargar sin guardar | `ctrl-l`, `f5` |
| `marcha` | Marcha / paro | `ctrl-space`, `ctrl-t`, `f8` |
| `cue` | Fijar el cue | `shift-ctrl-space`, `f9` |
| `ir_al_error` | Ir al error | `ctrl-g` |
| `diagnostico_siguiente` | Diagnóstico siguiente | `alt-j` |
| `diagnostico_anterior` | Diagnóstico anterior | `alt-k` |
| `ir_a_linea` | Ir a la línea | `alt-g` |
| `subir_numero` | Subir el número del cursor | `alt-a` |
| `bajar_numero` | Bajar el número del cursor | `alt-x` |
| `subir_numero_diez` | Subir el número del cursor (diez pasos) | `alt-shift-a` |
| `bajar_numero_diez` | Bajar el número del cursor (diez pasos) | `alt-shift-x` |
| `buscar` | Buscar | `ctrl-f` |
| `buscar_siguiente` | Buscar el siguiente | `f6` |
| `buscar_anterior` | Buscar el anterior | `f7` |
| `siguiente_pista` | Siguiente pista | `ctrl-o` |
| `recargar` | Recargar del disco | `f3` |
| `ordenes` | Línea de órdenes | `f2` |
| `completar` | Autocompletar | `f4` |
| `salir` | Salir | `ctrl-q` |
| `menu` | Menús | `f10` |
| `foco_codigo` | Foco: código | `alt-1` |
| `foco_sample` | Foco: sample | `alt-2` |
| `foco_tracker` | Foco: tracker | `alt-3` |
| `foco_mezcla` | Foco: mezcla | `alt-4` |
| `foco_efectos` | Foco: efectos | `alt-5` |
| `foco_lanes` | Foco: lanes | `alt-6` |
| `foco_scope` | Foco: scope | `alt-7` |
| `foco_espectro` | Foco: espectro | `alt-8` |
| `foco_ocupacion` | Foco: ocupación | `alt-9` |
| `foco_archivos` | Foco: archivos | `alt-0` |
| `visuales` | Scope y espectro del master | `alt-m` |
| `explorador_archivos` | Explorador de archivos | `alt-e` |
| `editor_mas_alto` | Editor más alto | `ctrl-alt-up` |
| `editor_menos_alto` | Editor más bajo | `ctrl-alt-down` |
| `mas_ancho` | Más ancho | `ctrl-alt-right` |
| `menos_ancho` | Menos ancho | `ctrl-alt-left` |
| `maximizar_editor` | Maximizar el editor | `alt-z` |
| `editor_flotante` | Editor flotante | `alt-w` |
| `flotante_arriba` | Mover el flotante arriba | `alt-shift-up` |
| `flotante_abajo` | Mover el flotante abajo | `alt-shift-down` |
| `flotante_izquierda` | Mover el flotante a la izquierda | `alt-shift-left` |
| `flotante_derecha` | Mover el flotante a la derecha | `alt-shift-right` |
| `modo_tocar` | Modo tocar | `esc` |
| `deshacer` | Deshacer | `ctrl-z`, `ctrl-u` |
| `rehacer` | Rehacer | `ctrl-r` |
| `explorador` | Explorador de samples | — |
| `tap_tempo` | Tap tempo | — |
| `macros` | Macros | — |
| `metronomo` | Metrónomo | — |
| `exportar` | Exportar la mezcla | — |
| `seccion_siguiente` | Saltar a la sección siguiente | — |
| `seccion_anterior` | Saltar a la sección anterior | — |
| `repetir_seccion` | Repetir la sección | — |
| `variante` | Alternar variante A/B | — |
| `resaltado` | Resaltado en vivo | — |
| `ocupacion` | Vista de ocupación | — |
| `solapes` | Solapes de frecuencia en vivo | — |
| `piano_roll` | Piano roll | — |
| `editar_roll` | Editar en el piano roll | — |
| `ventana_espectro` | Espectro | — |
| `panico` | Pánico: silenciar todo lo que suena | `f12` |
| `pausa_panico` | Pánico en pausa (otra vez: reanudar) | `shift-f12` |

| En `[tema]` | Para | Por defecto |
| --- | --- | --- |
| `nombre` | el tema de toda la interfaz (Ver › Tema lo cambia en vivo y lo guarda aquí) | `"darkvoid"` |
| `fondo` | `"tema"` pinta el fondo del tema en toda la pantalla; `"terminal"` deja el de la terminal (y su transparencia). Con un tema claro hace falta el del tema, y con `"terminal"` se avisa | `"tema"` |
| `realce` | aproxima el `glow` de darkvoid: palabras clave, funciones, nombres y operadores en negrita y algo más claros (`true`/`false`) | `false` |
| `negrita` | la negrita en toda la interfaz (`true`/`false`) | `true` |
| `cursiva` | la cursiva en toda la interfaz (`true`/`false`) | `true` |
| `subrayado` | el subrayado en toda la interfaz (`true`/`false`) | `true` |

| En `[colores]` | Para |
| --- | --- |
| `fondo` | fondo de toda la pantalla (con `[tema] fondo = "tema"`) |
| `texto` | texto normal |
| `fondo_panel` | fondo de los paneles que se limpian (explorador, visualizaciones, lanes) |
| `fondo_popup` | fondo de los menús, la paleta y las ventanas flotantes |
| `tenue` | texto secundario |
| `borde` | bordes de los paneles sin el foco |
| `acento` | lo elegido: la pista, la entrada de la paleta, los títulos |
| `acento2` | acento secundario (metrónomo) |
| `texto_sobre_acento` | texto sobre un fondo de color (lo elegido, `MUTE`, `SOLO`, avisos) |
| `borde_foco` | borde y título del panel con el foco |
| `cabecera` | fondo de la cabecera y de la barra de menús |
| `texto_cabecera` | texto de la cabecera |
| `seleccion` | fondo de la selección del editor |
| `cursor` | cursor del editor (con la paleta del tema) |
| `linea_actual` | fondo de la línea del cursor del editor (con la paleta del tema) |
| `numeros_linea` | números de línea del editor (con la paleta del tema) |
| `correcto` | en marcha, lo que va bien |
| `aviso` | avisos (limitador, confirmaciones, cambios fuera del editor) |
| `error` | errores |
| `informacion` | mensajes informativos |
| `linea_error` | fondo de la línea con error |
| `aviso_pasos` | paso con error en `steps("...")` |
| `busqueda` | fondo de lo encontrado en el editor |
| `onda` | forma de onda |
| `cortes` | marcas de los cortes |
| `corte_sonando` | el corte que suena en la onda |
| `corte_hueco` | la onda en un hueco entre cortes |
| `corte_solape` | la onda donde se solapan dos cortes |
| `sonando` | fondo del paso que suena en el tracker (el cursor de reproducción) |
| `texto_sonando` | texto del paso que suena en el tracker |
| `nivel` | medidores de nivel: lo bajo |
| `nivel_alto` | medidores de nivel: lo alto (el último cuarto) |
| `nivel_limitando` | medidores de nivel con el limitador actuando |
| `nivel_satura` | medidores de nivel saturando |
| `regla` | lo lleno de la línea del compás bajo la cabecera |
| `regla_vacia` | lo vacío de la línea del compás |
| `seccion` | la sección que suena en la línea de tiempo |
| `cue` | el cue en la cabecera |
| `mute` | pista en silencio (`M`, `MUTE`) |
| `solo` | pista en solo (`S`, `SOLO`) |
| `grabando` | lo que se graba (y la línea del compás grabando) |
| `hueco` | fondo de los pasos donde no suena nada en la vista de ocupación |
| `sugerencia` | fondo de los huecos que se sugiere rellenar en la vista de ocupación |
| `roll_tonica` | piano roll: fondo de las filas de la tónica (o de los do, sin `key()`) |
| `roll_escala` | piano roll: fondo de las filas de las notas de la escala de `key()` |
| `roll_fuera` | piano roll: notas fuera de la escala de `key()` |
| `roll_variacion` | piano roll: variaciones de `every`, `chance` y `fill` (en cursiva) |
| `roll_generado` | piano roll: lo generado (`euclid`, `rotate`, `mutate`, `shuffle`...), que no se edita |
| `roll_seleccion` | piano roll: fondo de la selección |
| `espectro_bajo` | espectro y espectrograma: lo flojo |
| `espectro_medio` | espectro y espectrograma: lo medio |
| `espectro_alto` | espectro y espectrograma: lo fuerte y el borde |
| `scope` | la línea del scope |
| `ruedas` | las ruedas (`pitchwheel`, `spiral`) |

| En `[colores.sintaxis]` | Para |
| --- | --- |
| `palabra_clave` | palabras clave: `local`, `function`, `if`, `for`, `return`, `end`, `and`… |
| `constante` | `true`, `false` y `nil` |
| `comentario` | comentarios: `-- …` y `--[[ … ]]` (también con niveles, `--[==[ … ]==]`) |
| `cadena` | cadenas: `"…"`, `'…'` y `[[ … ]]` (que pueden ocupar varias líneas) |
| `numero` | números: `120`, `0.5`, `1e-3`, `0xff` |
| `operador` | operadores: `+ - * / % ^ # == ~= <= >= .. =`… |
| `separador` | separadores: `, ; . :` |
| `delimitador` | paréntesis, corchetes y llaves |
| `funcion_api` | funciones y métodos de la API (`track`, `:steps`, `:fx`, `sh101`…), según el registro |
| `funcion` | llamadas a otras funciones (las tuyas) |
| `biblioteca` | la librería de Lua: `print`, `pairs`, `math`, `string.format`… |
| `parametro` | claves de las tablas de opciones que el registro conoce (`cutoff = 800`) |
| `clave` | otras claves de una tabla |
| `definicion` | nombres que se definen: tras `local`, `function` y `for`, y los parámetros |
| `variable` | los demás nombres (sin color en las paletas incluidas) |
| `nota` | notación: notas y grados (`c3`, `eb2`, `5`) |
| `silencio` | notación: silencio (`.`) |
| `acento` | notación: accent (`!`) |
| `legato` | notación: slide (`/`) y alargar el golpe (`_`) |
| `corte` | notación: el corte (`3`, `x`, una etiqueta) |
| `efecto_paso` | notación: efectos del paso entre llaves (`{lp=800}`) |
| `modificador` | notación: los demás sufijos (`'`, `^7`, `@0.5`, `r4`, `~800`) y el `+` de los acordes |
| `invalido` | lo que Lua no entiende: un número mal escrito (`3..4`) o un carácter suelto (`$`) |
| `fondo` | fondo del editor (sin ponerlo, el de la paleta: el de la terminal en `oscura`) |
| `texto` | color del texto sin clase (variables, espacios), sin ponerlo el de la paleta |

| En `[editor]` | Para | Por defecto |
| --- | --- | --- |
| `terminal` | comando que abre una terminal nueva para el editor en su ventana (`--split`); detrás va `tui --window-editor <script>` | — |
| `raton` | el ratón en la interfaz: clic, arrastrar y rueda (`true`/`false`) | `true` |
| `modo` | `"clasico"` o `"vim"` | `"clasico"` |
| `salir_insert` | las dos teclas seguidas que salen de Insert en vim | `"jk"` |
| `rueda_lineas` | líneas que desplaza cada paso suelto de la rueda (de 1 a 20); en una ráfaga (touchpad, rueda girada deprisa), un tercio | `3` |
| `rueda_columnas` | columnas que desplaza cada paso suelto de la rueda horizontal o de Shift y la rueda (de 1 a 40); en una ráfaga, un tercio | `6` |
| `margen` | líneas que se dejan a la vista por encima y por debajo del cursor al moverlo con las teclas o escribir (de 0 a 10) | `2` |
| `barras` | barras de desplazamiento finas a la derecha y abajo del editor, que se arrastran con el ratón (`true`/`false`) | `false` |
| `linter` | revisar el código mientras se escribe, sin ejecutarlo: sintaxis y uso de la API (`true`/`false`) | `true` |
| `linter_ms` | la pausa al escribir, en ms, tras la que se revisa (de 50 a 5000) | `300` |
| `pareja` | resaltar la pareja del paréntesis, corchete o llave junto al cursor (`true`/`false`) | `true` |
| `cerrar_pares` | al escribir `(`, `[`, `{` o una comilla, poner también la que cierra; escribir la que cierra delante de ella la salta, y Retroceso entre las dos las borra (`true`/`false`) | `false` |
| `guias` | líneas finas en la sangría, una por nivel (`true`/`false`) | `false` |
| `numeros_relativos` | los números de línea cuentan desde el cursor (la del cursor, con su número de siempre), como en vim (`true`/`false`) | `false` |
| `ajuste_numeros` | la tecla con la que la rueda cambia el número bajo el puntero: `"ctrl"`, `"alt"` o `"no"` (apagado); también vale para pulsar y arrastrar sobre el número | `"ctrl"` |
| `ajuste_invertir` | al revés: deslizar hacia arriba baja el número (si el desplazamiento natural del sistema lo pone al contrario de lo que esperas) | `false` |
| `ajuste_sensibilidad` | lo que mueve cada paso de la rueda (de 0.1 a 10): con 1, 60 pasos recorren el rango entero de un parámetro y un número sin rango cambia en su última cifra | `1` |
| `ajuste_pausa_ms` | la pausa sin eventos, en ms, que termina un gesto (de 100 a 3000): todo el gesto es un paso de deshacer | `400` |
| `ajuste_aceleracion` | más deprisa, más cambio: con los pasos de la rueda muy seguidos, cada uno cuenta por dos o por cuatro (`true`/`false`) | `false` |
| `sintaxis` | colorear el código según la paleta (`true`/`false`); con `NO_COLOR` o en ASCII, nunca | `true` |
| `paleta` | la paleta de colores de sintaxis: `"tema"` (la del tema de `[tema] nombre`: el editor sigue al tema) o una fija, `"oscura"` (la de `sampler`), `"clara"`, `"contraste"`, `"catppuccin-latte"`, `"catppuccin-frappe"` o `"darkvoid"` (Ver › Editor › «Paleta del editor: la siguiente» la cambia en la sesión); los colores sueltos, en `[colores.sintaxis]` | `"tema"` |
| `sintaxis_colores` | cuántos colores tiene la terminal para la sintaxis: `"auto"` (truecolor si `COLORTERM` lo dice; 16 con un `TERM` de consola como `linux`; si no, 256), `"truecolor"`, `"256"` o `"16"` | `"auto"` |
| `sintaxis_negrita` | palabras clave en negrita (y, con 16 colores, también las funciones de la API) (`true`/`false`) | `true` |
| `sintaxis_cursiva` | comentarios en cursiva (`true`/`false`; algunas terminales no la dibujan bien) | `true` |
| `fondo` | el fondo del editor con las paletas que traen el suyo (`clara`, `contraste`, `catppuccin-latte`, `catppuccin-frappe`, `darkvoid`): `"paleta"` lo pinta en todo el editor (margen y líneas vacías incluidos) o `"terminal"` deja el de la terminal. Sin escribirlo, sigue a `[tema] fondo`. Con `catppuccin-latte` (o `clara`) hace falta el de la paleta: sus colores no se leen sobre una terminal oscura, y con `"terminal"` se avisa | el de `[tema] fondo` |

| En `[resaltado]` | Para | Por defecto |
| --- | --- | --- |
| `activo` | resaltar lo que suena al arrancar (`true`/`false`; la paleta lo cambia en vivo) | `true` |
| `estilo` | `"fondo"`, `"subrayado"` o `"invertido"` | `"fondo"` |
| `colores` | un color o una lista, uno por pista en el orden del script (si hay menos, se repiten) | 8 de la paleta de 256 |
| `retardo_ms` | ms que se suman a la latencia que dice la salida de audio (de 0 a 1000) | `0` |

| En `[ocupacion]` | Para | Por defecto |
| --- | --- | --- |
| `visible` | enseñar la vista de ocupación al arrancar (`true`/`false`; la paleta la enseña y la oculta en vivo); sus colores, `hueco` y `sugerencia` en `[colores]` | `false` |

| En `[roll]` | Para | Por defecto |
| --- | --- | --- |
| `visible` | enseñar el piano roll al arrancar (`true`/`false`; la paleta lo enseña y lo oculta en vivo) | `false` |
| `zoom` | lo que es una columna: `"1/32"`, `"1/16"`, `"1/8"` o `"1/4"`; `"auto"`, el más detallado con el que cabe el ciclo entero (`z` y `Z` lo cambian a mano) | `"auto"` |
| `rejilla` | a cuánto se mueven el cursor, las notas y los clics: `"1/16"`, `"1/8"`, `"1/4"`, `"1/2"` o `"1/1"` | `"1/16"` |
| `ajustar` | la rejilla encendida al arrancar (`true`/`false`; `g` la cambia) | `true` |
| `escuchar_al_insertar` | suena la nota al insertarla con el teclado (nunca con el ratón ni al mover) | `false` |
| `terminal` | comando que abre una terminal nueva para el piano roll en su ventana; detrás va `tui --window-roll <script>` | la de `[editor] terminal` |

| En `[roll.teclas]` | Orden | Por defecto |
| --- | --- | --- |
| `insertar` | pone una nota en el cursor (sobre otra del mismo paso, la añade al acorde) | `enter`, `i` |
| `borrar` | quita la nota del cursor (de un acorde, solo esa) y sus `_` | `delete`, `backspace`, `x` |
| `subir` | un semitono arriba la nota del cursor o la selección (en cortes: el corte siguiente) | `+`, `=` |
| `bajar` | un semitono abajo (en cortes: el corte anterior) | `-` |
| `octava_arriba` | una octava arriba (en cortes: `^` +12) | `>` |
| `octava_abajo` | una octava abajo (en cortes: `^` -12) | `<` |
| `alargar` | un paso más (`_`) | `]` |
| `acortar` | un paso menos | `[` |
| `antes` | mueve la nota o la selección antes, lo que diga la rejilla | `,` |
| `despues` | mueve la nota o la selección después | `.` |
| `mas_volumen` | `@` +0.1 | `V` |
| `menos_volumen` | `@` -0.1 | `v` |
| `duplicar` | copia la selección (o la nota) justo detrás, sobre silencios | `d` |
| `seleccionar` | empieza o quita una selección de pasos en el cursor (también Shift y ←→) | `s` |
| `rejilla` | enciende o apaga la rejilla (apagada, todo va de paso en paso) | `g` |
| `tamano_rejilla` | la rejilla siguiente: 1/16, 1/8, 1/4, 1/2, 1/1 | `G` |
| `acercar` | más detalle en el tiempo (hasta 1/32) | `z` |
| `alejar` | menos detalle (hasta 1/4) | `Z` |
| `ajustar` | vuelve a ajustar la vista a la tesitura de la pista | `f` |
| `escuchar` | preescucha la nota del cursor (o la fila, en un hueco) | `space`, `p` |
| `siguiente` | a la nota siguiente | `tab` |
| `anterior` | a la nota anterior | `shift-tab` |
| `salir` | suelta las teclas (el piano roll se sigue viendo) | `esc` |

| En `[script]` | Para | Por defecto |
| --- | --- | --- |
| `memoria` | MB de memoria que puede usar el script en una carga (de 16 a 4096): si los pasa (un bucle que guarda sin parar), la carga se corta con un error y sigue sonando lo anterior. Una canción normal usa menos de 1 MB | `256` |
| `tiempo` | segundos que puede tardar una carga (de 0.5 a 60): si los pasa (un bucle infinito), se corta igual. Una canción normal tarda milisegundos | `2` |

| En `[voces]` | Para | Por defecto |
| --- | --- | --- |
| `limite` | notas de instrumento y voces de sintetizador que suenan a la vez entre todas las pistas (de 1 a 256); al llegar, una nota nueva roba la más antigua de cualquier pista (con el fundido mínimo). Aparte va el límite de cada pista (`voices` en el script) | `64` |

| En `[interfaz]` | Para | Por defecto |
| --- | --- | --- |
| `ascii` | dibujar las visualizaciones (y lo que tenga alternativa) solo con ASCII, sin Braille ni bloques, para una terminal que no los pinta | según `LANG`: sin UTF-8, `true` |
| `refresco` | cuadros por segundo de la interfaz (de 5 a 120): más, las visualizaciones van más suaves y gastan más; la entrada y el ratón no esperan al dibujo, y parado y en silencio no se vuelve a dibujar lo que no cambia | `30` |
| `visuales_hz` | cuadros por segundo del scope y el espectro del master cuando se ven (de 1 a 60), aparte de `refresco`: menos, gastan menos; las visualizaciones de Lua siguen el refresco general | `15` |
| `explorador` | el explorador de archivos a la izquierda (en una terminal de menos de 120 columnas se esconde solo y Alt-E lo abre encima); se guarda al cambiarlo con Alt-E | `true` |
| `ancho_explorador` | columnas del explorador (de 10 a 200; nunca más de dos quintos del ancho); `0`, las de siempre (26). Se guarda al arrastrar su borde o al cambiarlo con `<`/`>` o Ctrl-Alt-←→ | `0` |
| `alto_editor` | filas del editor abajo (de 4 a 200; siempre deja al menos 6 al sonido); `0`, un tercio del alto. Se guarda al arrastrar su borde de arriba o al cambiarlo con Ctrl-Alt-↑↓ | `0` |
| `onda` | cómo se dibuja la onda de los samples (en su panel, en la ventana sin editor y en la vista previa del explorador): `"puntos"` (Braille, 2×4 puntos por celda: cuatro veces más alto que las barras) o `"barras"` (bloques, una por columna). Sin ponerla, puntos, y barras con `bajo_consumo`; puesta, manda también con `bajo_consumo`. Con `ascii`, siempre barras en ASCII. Ver › Dibujo › «Onda: puntos o barras» la cambia en la sesión | `"puntos"` |
| `espectro` | cómo se dibuja el espectro del master en su panel: `"relleno"` o `"linea"` (puntos Braille), `"barras"` (bloques: lo que menos gasta) o `"espectrograma"` (el historial, que se desplaza a la izquierda, con la intensidad en la densidad de los puntos y en el color). Siempre con escala logarítmica y su eje de frecuencias | `"relleno"` |
| `bajo_consumo` | menos CPU y menos trabajo para la terminal (para la batería de un portátil): como mucho 15 cuadros por segundo, el scope y el espectro del master como mucho a la mitad (`visuales_hz` hasta 7), las visualizaciones del script recalculadas uno de cada dos cuadros, el scope y las ruedas sin Braille y la onda en barras (si no se fija `onda`). La entrada y el audio no cambian | `false` |
| `espectro_modo` | cómo se dibuja la ventana del espectro estéreo (Ventanas › «Espectro»): `"campo"` (la frecuencia en vertical, los graves abajo, y cada banda en horizontal según su paneo, con el centro en la mitad) o `"espejo"` (el canal izquierdo a la izquierda y el derecho a la derecha, los graves junto al centro). Se guarda al cambiarlo con `m` en la ventana; también va a su ritmo `visuales_hz` | `"campo"` |
| `regla_marcas` | marcas sobre la línea del compás bajo la cabecera: `"no"`, `"tiempos"` (una muesca por tiempo, según el compás de la canción) o `"pasos"` (una por paso; si no caben, las de los tiempos) | `"no"` |
| `regla_subcelda` | cómo crece la celda del frente de la línea del compás: `"media"` (medias celdas con `╾`: la línea sigue siendo una línea) u `"octavos"` (bloques `▏▎▍▌▋▊▉`: más fino, pero el frente es un bloque de toda la fila) | `"media"` |

| En `[dispositivos]` | Para | Por defecto |
| --- | --- | --- |
| `audio` | dispositivo de salida de audio, por su nombre (el de `tui --list-devices` o el panel de dispositivos); se guarda solo al elegirlo en el panel; `--audio-device` manda sobre él | el predeterminado |
| `midi_entrada` | puerto MIDI de entrada, por su nombre sin los números de ALSA del final (`"Seaboard:Seaboard MIDI 1"`); `--midi-in` manda sobre él | el puerto virtual |
| `midi_salida` | puerto MIDI de salida, igual; `--midi-out` manda sobre él | el puerto virtual |
| `terminal` | comando que abre una terminal nueva para el panel de dispositivos en su ventana (`"kitty --class sampler-dispositivos -e"`); detrás va `tui --window-devices <script>` | la de `[editor] terminal` |

| En `[samples]` | Para | Por defecto |
| --- | --- | --- |
| `carpeta` | carpeta de samples global, compartida entre canciones (`"~/songsproject/samples"`; `~` es tu carpeta de casa; relativa, respecto a la de `config.toml`): sale en el explorador y `sample("x.wav")` la mira después de la carpeta del script y la `samples/` del proyecto | — |

<!-- config:fin -->

### MIDI

Con `--allow-midi` (`tui --edit canción.lua --allow-midi`), la interfaz
abre dos puertos MIDI virtuales de ALSA. A **sampler entrada** conéctale un
teclado, unos pads o un secuenciador con `aconnect` (`aconnect -l` lista
los puertos; `aconnect "Mi teclado" "sampler"`) o desde su programa. O,
sin `aconnect`, elígelo en el panel de dispositivos (F1 «Dispositivos»,
ver «Dispositivos: audio y MIDI» más abajo), o al arrancar con
`--midi-in "Mi teclado"`. Cada
nota dispara un corte de la pista seleccionada, igual que los pads del
modo tocar (con su forma, su choke y su volumen), y la velocidad de la
nota es el volumen del golpe. La nota 36 (el bombo de General MIDI) es el
corte 1, la 37 el 2... Si la pista seleccionada es un instrumento, cada
nota suena a su altura real respecto a la raíz (`root = "A3"` y la nota 64,
E4, suenan siete semitonos por encima) y dura hasta su note off, que
dispara el release; `nota_base` no cuenta. Se puede cambiar en la
configuración:

```toml
[midi]
nota_base = 60     # la nota del corte 1
canal = 10         # solo este canal (sin él, todos)
reloj = true       # el reloj MIDI pone el tempo
macros = [21, 22]  # el CC 21 mueve la macro 1 y el 22 la 2
```

Con `macros`, cada controlador (CC) de la lista mueve una macro del script
(`macro()`), en el orden en que aparecen: de 0 a 127 es de 0 a 1. Un CC que
mueve una macro no llega como expresión a las notas.

#### MIDI learn: un mando para cada parámetro

Para mover con un mando de tu controlador cualquier parámetro que se mueve
de forma continua (los «continuo» de la tabla «Qué se puede automatizar»:
el corte de un filtro, el `drive` de una distorsión, el volumen, el pan o
un envío de una pista, un parámetro de un sintetizador o de los buses):

1. F1 «MIDI learn»: la lista de lo que se puede asignar, por pista
   (`drums · lowpass.cutoff`, `drums · gain`, `bass · synth.cutoff`,
   `bus · reverb.size`...). Escribe para filtrar, ↑ ↓ y Enter.
2. Mueve el mando: queda asignado (su CC y su canal), con el rango entero
   del parámetro y curva logarítmica si es una frecuencia o un tiempo. Esc
   cancela. Un CC mueve una sola cosa: si ya movía otra, la suelta.
3. F1 «Mandos MIDI»: la lista (parámetro, CC, canal, rango y curva). Supr
   borra, `c` cambia la curva (`lin`, `log`, `cuad`: más fino abajo), `l`
   le asigna otro mando y Enter deja escrita la orden `mando 1 200 8000
   log` para cambiar el mínimo, el máximo y la curva.

**Cómo entra**: la asignación va al motor con la canción y entra al
compás; lo que mueves, ya, suavizado (el CC llega en 128 escalones: se
siguen en 30 ms y luego con el suavizado de siempre del parámetro), sin
clics. Si el parámetro tiene una curva (`ramp`, `lfo`, `macro`), el mando
manda mientras se mueve (entra en 30 ms) y, quieto 1,5 s, se la devuelve
en medio segundo. Si es un valor fijo, se queda donde lo dejes (también al
recargar). La primera vez que se mueve, el parámetro va de golpe (en esos
30 ms) a donde está el mando.

**Dónde se guarda**: en el proyecto, una línea por mando
(`mando = 1 21 drums lowpass.cutoff 200 8000 log`; canal `*` es
cualquiera; la pista `bus`, los buses); sin proyecto, con «guardar».
Van por nombre, así que siguen valiendo si cambias el orden de las pistas
o de los efectos (dos del mismo efecto: `lowpass#2.cutoff`). F1 «Exportar
los mandos MIDI a la configuración» los escribe en `config.toml`, y un
proyecto que no tiene los suyos usa esos:

```toml
[midi]
mandos = [
  "1 21 drums lowpass.cutoff 200 8000 log",
  "* 74 bus reverb.size 0 1 lin",
]
```

El panel de dispositivos dice cuántos hay, el último CC que llegó (para
saber qué manda tu controlador) y si uno espera el suyo. Un CC asignado no
mueve una macro (`[midi] macros`) ni llega como expresión a las notas.
**Si no responde**: sin `--allow-midi` no llega nada; si la carga avisa
«ese parámetro no está en el script», la pista o el efecto ya no se llaman
así (bórralo de la lista y asígnalo otra vez). Los efectos de los grupos,
los de un corte y los parámetros por golpe o por grano no se asignan (no
se mueven dentro de un golpe).

Con `reloj = true`, el reloj MIDI que llegue (24 pulsos por negra) pone el
tempo: se calcula con los pulsos de las últimas cuatro negras (por mínimos
cuadrados, así el jitter no lo mueve) y solo cambia si cambia de verdad;
entra al empezar el compás, como un `bpm()`. Start y Continue arrancan el
secuenciador y Stop lo para. Sin `--allow-midi` no se abre nada.

**Expresión por nota (MPE, Roli Seaboard).** Un sintetizador con
`:mpe{ ... }` (ver la API) recibe el pitch bend, la presión y el CC74
(«slide») de cada nota MIDI en vivo. Con un controlador MPE, cada nota
llega por su propio canal (del 2 al 16; el 1 es el maestro) y lo que llega
por ese canal es solo de ella: cada dedo dobla, aprieta y desliza su nota.
Se activa en la configuración:

```toml
[midi]
mpe = true         # cada nota en su canal (zona baja: el 1 es el maestro)
bend = 48          # semitonos del bend entero de una nota (48 con MPE, 2 sin él)
```

Con `mpe = true`, `canal` no filtra (las notas llegan por todos). El bend
del canal maestro (±2 semitonos) se suma al de todas las notas. Lo que un
canal trae antes de la nota (el bend del dedo al caer fuera del centro)
es con lo que la nota empieza. Sin `mpe`, lo de un canal (bend, presión de
canal, CC74) mueve todas sus notas, como en un teclado de siempre, y la
presión por nota (aftertouch polifónico) solo la suya. `bend` tiene que
coincidir con el del controlador (en el Seaboard, el de su app,
ROLI Dashboard o Equator). Para conectar el Seaboard, elígelo en el panel
de dispositivos (F1 «Dispositivos», *MIDI de entrada*): se guarda por su
nombre y la próxima vez se conecta solo. O a mano: `aconnect -l`, y
`aconnect 24:0 129:0` (sus números cambian al reiniciar: mira los de
«Seaboard» y «sampler entrada»). Con un sintetizador mono (`acid`,
`sh101`), la expresión es la de la nota que suena; para que cada dedo
tenga la suya, uno polifónico: `subharm{ voices = 6 }`.

**Salida hacia un synth (Surge XT).** Con `--allow-midi` también se abre
**sampler salida**. Una pista con `:midi(canal, nota_base)` manda cada
golpe como una nota: el corte 1 es `nota_base`, el 2 la siguiente... La
velocidad sale del volumen del paso y cada nota dura lo que su paso. En
un instrumento va sin `nota_base` (`:midi(2)`): cada nota, también las de
un acorde, sale a su altura (la raíz más sus semitonos) y dura su paso y
sus `_`. El sample sigue sonando; para oír solo el synth, `:gain(0)`. Para tocar con
Surge XT:

1. Abre Surge XT (la versión independiente, o en tu DAW) y, en sus
   opciones de audio y MIDI, elige como entrada **sampler salida**. O,
   al revés, elige su puerto en el panel de dispositivos (F1
   «Dispositivos», *MIDI de salida*). O conéctalos a mano: `aconnect -l` lista los puertos con sus números y
   `aconnect 128:1 129:0` une el del sampler (cliente:puerto) con el de
   Surge.
2. Pon en Surge el canal que use la pista (o que escuche todos).
3. Para grabar lo que suena en Surge por PipeWire: `wpctl status` o
   `pw-cli ls Node` dan el nombre de su nodo, y `pw-record --target
   "Surge XT" surge.wav` lo graba a un WAV, que luego puedes cortar como
   cualquier otro sample.

Las notas salen en cuanto el motor las da, con su frame exacto; el retraso
y el jitter son los del bloque de audio y del bucle de la interfaz (unos
pocos ms). No lo he podido probar con dispositivos reales: la lógica está
probada con un destino simulado.

> **Usado en el tutorial:** [paso 9, Líneas melódicas](PRIMERA-CANCION.md#paso-9-líneas-melódicas).

### Dispositivos: audio y MIDI

Por dónde suena y por dónde entra y sale el MIDI se ve y se cambia en el
**panel de dispositivos**: F1 «Dispositivos». Tiene tres listas, *Audio de
salida*, *MIDI de entrada* y *MIDI de salida*, con el que está en uso
marcado con `●` y el predeterminado del sistema señalado. Arriba dice por
dónde suena ahora: el dispositivo, la frecuencia, los canales y la
latencia. Abajo, el último aviso.

| Tecla | Qué hace |
| --- | --- |
| ↑ ↓ (Inicio, Fin) | Mover el cursor por la lista |
| ← → o Tab | Pasar a otra lista (el cursor va al que está en uso) |
| Enter | Usar ese dispositivo (y guardarlo en `config.toml`) |
| `r` | Volver a leer las listas (no se leen solas) |
| Esc o `q` | Cerrar el panel |

Al lado de *MIDI de entrada* hay un indicador, `○ nota`, que se enciende
(`● nota`) un momento cada vez que llega una nota: así se comprueba que el
teclado llega, sin tener que oírlo. Las listas no se leen en bucle: si
enchufas algo, `r` (o F1 «Refrescar los dispositivos»).

Para verlos sin abrir la interfaz, `tui --list-devices`: los de salida de
audio con sus canales, frecuencias y su identificador de ALSA, y los
puertos MIDI. Para preguntar a cada tarjeta qué admite, cpal la abre un
momento.

**Cambiar el audio.** Enter sobre otro dispositivo de *Audio de salida*:
se abre el nuevo y, si se abre bien, el que sonaba baja a cero en 5 ms y
el nuevo sube en otros 5 ms, sin clic. El cambio es al momento, no al
final del compás: la canción se queda quieta esos milisegundos y sigue en
el mismo paso, con todo lo que tenía (no se recarga nada). Si el nuevo no
se puede abrir, sigue sonando el que estaba y lo dice. Todos los
dispositivos se abren a la frecuencia con la que arrancó el motor (la del
primero, normalmente 48000 Hz). Los samples ya están convertidos a ella,
así que uno que no la admita se rechaza (con PipeWire no pasa: acepta
cualquiera).

**La latencia** que se ve es la que mide la propia salida: lo que tarda
en oírse lo que se calcula. El resaltado del código en vivo y el cursor
del tracker la siguen solos, también al cambiar de dispositivo. Si aun
así ves el resaltado adelantado, ajústalo con `[resaltado] retardo_ms`.

**MIDI.** Cada lista de MIDI empieza por su puerto virtual («sampler
entrada», «sampler salida»), que es el de siempre: se conecta desde fuera
con `aconnect`. Debajo están los puertos del sistema (un teclado USB, el
Seaboard, Surge XT...). Enter sobre uno conecta el sampler directamente a
ese puerto en lugar del virtual. Solo hay uno a la vez por lado, y el
audio no se entera. Los puertos se nombran sin los números de ALSA del
final (`Seaboard:Seaboard MIDI 1`, no `... 24:0`), que cambian de un
arranque a otro.

**Lo elegido se guarda** en `config.toml`, en `[dispositivos]`, y la
próxima vez arranca con eso:

```toml
[dispositivos]
audio = "Auriculares USB"
midi_entrada = "Seaboard:Seaboard MIDI 1"
midi_salida = "Surge XT:Surge XT MIDI In"
terminal = "kitty --class sampler-dispositivos -e"
```

Solo se cambian esas líneas; el resto del archivo, comentarios incluidos,
se queda como estaba. Si al arrancar lo guardado no está (los auriculares
no están enchufados), suena por el predeterminado (o abre el puerto MIDI
virtual) y lo avisa en la línea de estado. Para una vez, la línea de
órdenes manda sobre el archivo sin cambiarlo:

```sh
tui --edit cancion.sampler --allow-audio --audio-device "Auriculares USB"
tui --edit cancion.sampler --midi-in "Seaboard:Seaboard MIDI 1" --midi-out "Surge XT:Surge XT MIDI In"
```

`--audio-device` va con `--allow-audio`. `--midi-in` y `--midi-out` abren
el MIDI aunque no pongas `--allow-midi`. Sin `--allow-audio`, el panel
enseña solo la salida nula (no se lista ni se abre la tarjeta); sin MIDI,
las listas de MIDI dicen cómo encenderlo.

**En su propia ventana.** F1 «Abrir el panel de dispositivos en su
ventana» lo abre en una terminal nueva con el comando de
`[dispositivos] terminal` (si no lo hay, con el de `[editor] terminal`).
Desde otra terminal o por SSH, `tui --window-devices cancion.sampler`
conecta con la principal de ese script. Usa un socket aparte del del
editor, con las mismas reglas: solo tu usuario, nada de red. Se puede
tener el editor y el panel fuera a la vez. La ventana no abre nada por su
cuenta: lo que eliges se lo pide a la principal, que es la que tiene los
dispositivos. Ctrl-Q, `q` o Esc la cierran y la principal sigue. F1
«Volver a meter el panel de dispositivos en la principal» la cierra y
abre el panel encima de la principal. Si la terminal no se puede lanzar
(no existe, o se cierra sin abrir el panel), lo dice y abre el panel en
la principal. En Hyprland, una regla para que flote:

```
windowrulev2 = float, class:^(sampler-dispositivos)$
```

#### Si no suena nada

1. ¿Abriste con `--allow-audio`? Sin él, el motor avanza sin abrir la
   tarjeta (el panel dice «salida nula»).
2. Mira la línea de arriba del panel: por dónde dice que suena. Si es la
   salida nula, todos los dispositivos fallaron: elige uno.
3. Con PipeWire (Gentoo, Asahi), elige `pipewire` o `default`: los dos
   van al grafo de PipeWire, y allí decides a qué altavoz o auricular
   (`wpctl status`, `wpctl set-default <id>`, o `pavucontrol`). Los
   `hw:` y `plughw:` van directos a la tarjeta, sin PipeWire. Si PipeWire
   ya la está usando, suelen dar «dispositivo ocupado».
4. El volumen: `wpctl get-volume @DEFAULT_AUDIO_SINK@` (y que no esté en
   mute). En el sampler, ninguna pista en solo y el master de la
   cabecera con nivel.
5. `pw-top` enseña si el sampler está en el grafo y si tiene cortes
   (*xruns*). El panel también cuenta los cortes de la salida.

#### Si no llega el MIDI

1. Abre el panel y toca: si `○ nota` no se enciende, no llega nada.
2. ¿Está el puerto en *MIDI de entrada*? Si no, `r`. Si sigue sin salir,
   el sistema no lo ve: `aconnect -l` (o `aseqdump -l`) lista lo que hay.
3. Elígelo con Enter, o conéctalo al puerto virtual con
   `aconnect "Mi teclado" "sampler"`.
4. `aseqdump -p "Mi teclado"`, en otra terminal, enseña lo que manda:
   si ahí no sale nada, el problema es del teclado o del cable.
5. Si se enciende pero no suena: `[midi] canal` filtra un solo canal, la
   pista seleccionada (Ctrl-O) es la que toca, y las notas por debajo de
   `nota_base` no disparan nada.

midir no avisa cuando se desenchufa un puerto. Al refrescar (`r`), si el
que estaba en uso ya no está, vuelve al virtual y lo dice. Con la salida
sí se nota: si un mensaje no se puede mandar, vuelve al virtual.

#### Auriculares y Bluetooth

- **Auriculares USB que se desenchufan**: el sampler lo nota y, sin
  pararse, vuelve al dispositivo de antes (o, si no, al predeterminado) y
  lo avisa. Lo guardado no cambia: la próxima vez que arranques con ellos
  enchufados, sonará por ellos. Al volver a enchufarlos en marcha, `r` y
  Enter.
- **Auriculares en el jack** de la laptop: son la misma tarjeta. PipeWire
  cambia de altavoces a auriculares él solo y el sampler sigue igual.
- **Bluetooth**: suele tener 150-300 ms de latencia, y el panel la
  enseña. El resaltado la sigue, pero tocar en vivo (pads, MIDI) se nota
  tarde: para tocar, mejor con cable; el Bluetooth, para escuchar. Va
  siempre por PipeWire (elige `pipewire` o `default` y el auricular en
  `wpctl`). El códec, y con él la latencia, se elige en PipeWire
  (`pavucontrol`, pestaña de configuración). Si PipeWire lleva el sonido
  a otro sitio por su cuenta, el sampler lo dice («el sistema llevó ... a
  otro dispositivo») y sigue sonando.

> **Usado en el tutorial:** [paso 9, Líneas melódicas](PRIMERA-CANCION.md#paso-9-líneas-melódicas).

### Editor

Los del widget de texto (`ratatui-textarea`): flechas para moverse, Tab
indentar (salvo con el autocompletado o un parámetro pendiente), Ctrl-Z o
Ctrl-U deshacer, Ctrl-R rehacer, Ctrl-C copiar, Ctrl-X cortar, Ctrl-Y pegar,
Ctrl-K borrar hasta el final de la línea, Ctrl-W borrar la palabra
anterior.

**Moverse.** Con Shift, todas seleccionan desde donde estaba el cursor:

| Tecla | Qué hace |
| --- | --- |
| Ctrl-← / Ctrl-→ | Palabra anterior / siguiente (con Shift, selecciona por palabras) |
| Inicio / Fin (o Ctrl-A / Ctrl-E) | Principio / final de la línea (Ctrl-Alt-←→ cambian ahora el ancho del explorador o del flotante) |
| Ctrl-Inicio / Ctrl-Fin (o Alt-< / Alt->) | Principio / final del texto (Ctrl-Alt-↑↓, que también lo hacían, cambian ahora el alto del editor) |
| Alt-G | Ir a la línea N (abre `linea ` en la línea de órdenes; Ctrl-G sigue siendo ir al error) |
| Ctrl-↑ / Ctrl-↓ | Párrafo anterior / siguiente (hasta la línea en blanco) |
| RePág / AvPág (o Alt-V / Ctrl-V) | Una pantalla arriba / abajo |

**Buscar.** Ctrl-F abre `buscar ` en la línea de órdenes: escribe el
texto y Enter lleva el cursor a la primera vez que sale desde donde está y
resalta todas; el mensaje dice cuál es y cuántas hay (`«track»: 2 de 5`).
F6 va a la siguiente y F7 a la anterior (dan la vuelta al llegar al final
o al principio). El texto se busca tal cual, no es una expresión regular
(`fx("` vale), y si no tiene mayúsculas no las distingue (`track` encuentra
`Track`; `Track`, solo `Track`). `buscar` sin texto quita el resaltado.
Ctrl-F era en el widget un sinónimo de → (al estilo de emacs); → sigue
igual. Las tres teclas se cambian en `[teclas]` (`buscar`,
`buscar_siguiente`, `buscar_anterior`).

**Comodidades** (cada una se apaga o se enciende en `[editor]`):

- Con el cursor sobre un paréntesis, corchete o llave (o justo detrás),
  se resaltan él y su pareja (`pareja`, encendida). Los de dentro de
  cadenas y comentarios no cuentan.
- Con `cerrar_pares = true` (apagado por defecto), al escribir `(`, `[`,
  `{` o una comilla se pone también la que cierra, con el cursor en
  medio; escribir la que cierra justo delante de ella la salta, y
  Retroceso entre las dos borra las dos (un Ctrl-Z las devuelve). No se
  dobla delante de una palabra ya escrita, ni una comilla tras una letra
  (`don't`) o dentro de una cadena.
- Con `guias = true` (apagado por defecto), una línea fina por cada nivel
  de sangría (el nivel es la sangría más pequeña del texto, de 2 a 8
  espacios).
- Con `numeros_relativos = true` (apagado por defecto), los números de
  línea dicen a cuántas líneas del cursor está cada una (la del cursor
  lleva su número de siempre), como en vim.
- Comentar y descomentar: «Comentar o descomentar líneas» en la paleta,
  con la línea del cursor o las seleccionadas.
- Buscar resalta todas las veces que sale el texto (ver arriba).

**Portapapeles del sistema.** Ctrl-C y Ctrl-X mandan la selección
también al portapapeles del sistema: por OSC 52 (la terminal lo guarda;
funciona por SSH, y dentro de tmux con `set -g set-clipboard on`) y, si
está instalado, por `wl-copy` (Wayland). Ctrl-Y pega lo que haya en el
portapapeles del sistema si `wl-paste` está instalado y contesta en un
cuarto de segundo (se deshace de una vez, como un pegado); si no, lo
último copiado en el editor. Sin ninguno de los dos, todo funciona igual
que siempre dentro del editor.

Pegar desde el terminal (Ctrl-Shift-V, el botón central o el menú del
terminal) pone el texto tal cual en el cursor: con sus líneas y su
sangría, sin abrir el autocompletado, sin aceptar la opción que tenga
abierta y sin disparar atajos ni plantillas. Un solo Ctrl-Z lo deshace
entero. La interfaz pide al terminal el pegado entre corchetes (bracketed
paste) al entrar y lo quita al salir; si el terminal no lo sabe hacer, una
ráfaga de teclas con saltos de línea también se toma como un pegado. En la
línea de órdenes (F2) solo entra la primera línea, y en el modo tocar no
se pega nada.

**Ratón.** Un clic lleva el cursor a donde se pulsa (también con el texto
desplazado y en las líneas largas) y arrastrar selecciona (Ctrl-C lo
copia). La rueda desplaza el texto **sin mover el cursor**: tres líneas
cada paso (`rueda_lineas` en `[editor]`); la rueda horizontal, o Shift y
la rueda, lo lleva de lado por las líneas largas (seis columnas,
`rueda_columnas`), hasta el final de la más ancha que se ve. Los gestos
del touchpad llegan como muchos pasos seguidos: dentro de esa ráfaga cada
paso mueve un tercio, y el texto se desliza en vez de saltar. En cuanto
escribes o mueves el cursor con las teclas, la vista vuelve a él con dos
líneas de margen por encima y por debajo (`margen`, de 0 a 10). Con
`barras = true`, el editor tiene barras de desplazamiento finas a la
derecha (y abajo, si alguna línea no cabe) que dicen qué parte se ve; se
pulsan o se arrastran para ir a otra parte. Funciona en el modo editor sin
nada abierto encima (la paleta, la línea de órdenes...), también en la
ventana del editor de `--split`. En la vista del sample, arrastra las
marcas de los cortes (ver «ajuste manual de cortes»). Mientras la interfaz tiene el ratón, la
terminal no selecciona sola: **Shift y arrastrar** selecciona como siempre
para copiar con la terminal (en casi todas; en algunas, Alt). Dentro de
tmux, si no llegan los clics, `set -g mouse on`. Con `raton = false` en
`[editor]`, la interfaz no pide el ratón.

**Ajustar números con el ratón.** Con **Ctrl y la rueda** (en el touchpad,
Ctrl y deslizar con dos dedos) sobre un número del código, el número
cambia: hacia arriba sube y hacia abajo baja (la rueda horizontal, a la
derecha sube). No hace falta pulsarlo antes: vale el que está bajo el
puntero. Con Ctrl pulsado, el número bajo el puntero se resalta, y
mientras cambia, la línea de abajo del editor dice qué es, su valor con la
unidad, su rango con una barra y cuándo se oye:

```text
◆ fx("filter") cutoff = 3366 Hz  ━━━━━━━━━━━╾────  20–20000 Hz · log  en vivo · Esc cancela
```

- **Un gesto, un paso de deshacer.** Todo lo que cambia mientras deslizas
  es un solo cambio: un Ctrl-Z lo deshace entero. La terminal no avisa de
  cuándo sueltas Ctrl ni de cuándo levantas los dedos, así que el gesto
  acaba cuando dejas de deslizar (400 ms sin pasos, `ajuste_pausa_ms`) o
  con cualquier otra cosa: una tecla, un clic, o el puntero en otro número
  o fuera del editor. Entonces se queda el último valor y **se carga**:
  entra en el compás siguiente, como con Ctrl-L. **Esc** durante el gesto
  lo cancela y deja el número como estaba.
- **Cuánto cambia.** Si el número es el valor de un parámetro de la API
  (la clave de una tabla de `fx`, de un sintetizador, de `instrument`, de
  `grains`... o el argumento de `:gain`, `:pan`, `:pitch`, `:formant`,
  `:swing` y el nivel de `:send`), sigue su rango y no sale de él: 60 pasos
  lo recorren entero (un deslizamiento largo), y las frecuencias y los
  rangos muy anchos van en escala logarítmica (cada paso de `cutoff` son
  unos dos semitonos). Los enteros (`bits`, `voices`, `sub_div`...) van de
  uno en uno. Un número que no es de un parámetro (`bpm(170)`, el `8` de
  `slice(8)`, `print(1.25)`) cambia de 1 en 1 si es entero o en su última
  cifra si tiene decimales (`0.25`, de 0,01 en 0,01). `ajuste_sensibilidad`
  (de 0.1 a 10) multiplica lo que mueve cada paso; con `ajuste_aceleracion
  = true`, los pasos muy seguidos cuentan doble o cuádruple.
- **El formato se conserva:** mismos decimales (o los que hagan falta
  para que el paso se vea: `gain(0.8)` sube a `0.87`), el signo, nunca
  notación científica; la línea se alarga o se acorta lo justo.
- **El touchpad.** Cada paso cambia como mucho lo de un paso, y caben 60
  por segundo: deslizar muy deprisa no se dispara. Si el gesto acaba por
  otra cosa (Esc, el puntero en otro número), lo que siga llegando de esa
  ráfaga (la inercia) no cambia nada hasta una pausa de 150 ms.
- **Con un botón:** Ctrl, pulsar sobre el número y arrastrar: a la
  derecha o hacia arriba sube. Soltar acaba el gesto (si el «soltar» se
  pierde, la pausa lo acaba igual).
- **Con el teclado:** Alt-A sube y Alt-X baja el número del cursor (o el
  primero a su derecha en la línea); con Shift, de diez pasos en diez. En
  vim, en Normal, Ctrl-A y Ctrl-X. Se cambian en `[teclas]`
  (`subir_numero`, `bajar_numero`, `subir_numero_diez`,
  `bajar_numero_diez`).

**Qué números valen:** cualquiera escrito tal cual (enteros, decimales y
negativos): en los argumentos de una llamada, en los campos de una tabla,
en una variable (`local nivel = 0.8`) o dentro de una expresión, en
cualquier línea y varios por línea. Los que no son el valor entero de un
parámetro del registro (una variable, `gain(0.5 * x)`) se ajustan sin
rango. **No** valen, y la interfaz lo dice si lo intentas: los números
dentro de una cadena (los patrones de `steps("1 . 3 .")` y las llaves
`3{lp=800}` de la mini-notación: en esta versión, no), los de los
comentarios, y los hexadecimales y con exponente (`0x10`, `1e3`).

**Qué modificador usar en cada terminal.** El de `ajuste_numeros` en
`[editor]`: `"ctrl"` (por defecto), `"alt"` o `"no"` (apagado). Shift no se
puede: casi todas las terminales lo usan para seleccionar sin pasar el
ratón al programa.

- **kitty**, con su configuración de siempre, no usa Ctrl y la rueda para
  nada y se los pasa al programa (el tamaño de la letra va con
  Ctrl-Shift-+ y Ctrl-Shift--). Con un touchpad, cada «línea» de
  desplazamiento es un paso; en Linux, kitty no suele añadir inercia.
- **tmux** (con `set -g mouse on`) pasa la rueda al programa que la pide;
  si Ctrl y la rueda no llegan (depende de la versión), añade a
  `~/.tmux.conf`: `bind -n C-WheelUpPane send -M` y `bind -n
  C-WheelDownPane send -M` (con Alt, `M-WheelUpPane` y `M-WheelDownPane`).
- **foot, Alacritty, WezTerm, GNOME Terminal:** si la terminal o el
  escritorio se quedan Ctrl y la rueda para el zoom, usa `ajuste_numeros =
  "alt"`. En Hyprland, mira que ningún `bind` use `CTRL, mouse_up` o
  `mouse_down` (los de por defecto usan la tecla Super).

La primera vez en la sesión que la rueda pasa por encima de un número sin
el modificador (y nunca ha llegado con él), la línea de mensajes recuerda
el gesto y la alternativa: así se nota si la terminal se lo está quedando.

**Cuándo se oye.** Mientras deslizas, el texto con el número nuevo se
evalúa aparte (20 veces por segundo como mucho, en otro hilo, sin tocar lo
que suena) y se compara con lo que suena. No importa cómo esté escrito el
número: en la tabla del efecto, en una variable que usan dos pistas, en
una cuenta (`cutoff = base * 2`). La línea del gesto dice lo que sale:

| La línea dice | Qué cambia | Cuándo se oye |
| --- | --- | --- |
| **en vivo** | el valor de un parámetro continuo que ya existe: los de los efectos de pista (`cutoff`, `q`, `mix`, `drive`, `level`...), `:gain`, `:pan`, los envíos, los parámetros continuos de los sintetizadores (`synth`, `sh101`, `subharm`, `kick`, `fm`), los de los buses (`bus()`: `size`, `level`, `feedback`...), el valor de partida de una macro (`macro_init`) y los puntos de una lane (su valor y su posición) | ya: el sonido lo sigue con un suavizado de unos milisegundos, sin escalones ni clics |
| **en el siguiente golpe** | lo que cada golpe lee al nacer: los valores de los pasos (los de `3{lp=800}` o `x@0.5`, si salen de una variable o una cuenta: los escritos dentro de la cadena no se ajustan con el ratón), la forma de los cortes (`attack`, `release`, `pan`, `length`, `crossfade`, `bend`, `bend_time`, `formant` de `cortes:set`), `:pitch`, `:formant`, `:swing`, `:humanize`, los efectos de un corte (`cortes:fx`), los granos, y los parámetros por golpe del bombo (`sweep_t`, `tail`...) | en el golpe siguiente de esa pista (el que ya suena sigue como empezó) |
| **automatizado (…)** | el valor escrito de un parámetro que sigue una curva (`ramp`, `lfo`, una lane o una macro) | mientras la curva mande, no se oye: el cambio queda en el código y entra al soltar, con la carga |
| **al compás siguiente (motivo)** | todo lo estructural: los pasos y patrones, los cortes y sus límites (`slice(8)`, `slice_at`), qué pistas, efectos o lanes hay y de qué tipo, los parámetros que no son continuos (`bits`, `voices`, `wave`, `stages`, el `time` del delay, la ADSR del FM...), las longitudes y divisiones, el tempo (`bpm`: el motor lo cambia al empezar el compás, para no mover la rejilla a mitad), los grupos, los mod sets, las visualizaciones; también una canción con secciones o variantes, un texto que falla con ese valor, un script que no da lo mismo dos veces (azar sin semilla) y un texto con cambios sin cargar | al acabar el gesto, con la carga, al empezar el compás siguiente |

Por qué así: lo que es solo un número de algo que ya está sonando se
puede cambiar sin tocar nada más; lo que cambia la forma de la canción
tiene que entrar entero y a la vez, al compás, para que nunca suene una
mezcla de lo viejo y lo nuevo. Si un mismo número mueve cosas de dos
filas (una variable que va a un volumen y a un pitch), se oye cada una
cuando le toca.

- **Al acabar** el gesto, el texto se carga (un paso de deshacer) y entra
  en el compás siguiente; justo entonces se retira lo que sonaba en vivo,
  y como es el mismo valor, no hay salto (si hubiera una diferencia, se
  empalma en 20 ms). Lo que suena y lo que dice el texto acaban siempre
  igual.
- **Esc** devuelve el número y el sonido a como estaban (en unos 20 ms,
  sin esperar al compás).
- **Si el texto falla** con un valor, ese valor no suena (la línea dice
  «al compás siguiente (el script falla: …)»); si el gesto acaba ahí, la
  carga falla, el error sale en el editor, y todo vuelve a lo que sonaba.
- **Guardar (Ctrl-S), cargar o recargar del disco** a mitad del gesto lo
  acaba antes, con su último valor.
- **Quién manda**: mientras dura el gesto, el valor que mueves manda sobre
  un mando MIDI asignado al mismo parámetro y sobre el corte por paso
  (`3~800`) del primer filtro; al acabar, el mando vuelve a mandar si lo
  habías movido (como siempre con los mandos). Lo que sigue una lane, un
  `ramp`, un `lfo` o una macro no se toca: lo dice «automatizado».
- **Con un script con azar sin semilla** (`chance` sin `seed`), evaluarlo
  dos veces no da lo mismo, así que la comparación no sirve; entonces solo
  suena en vivo un número escrito tal cual como valor de un parámetro
  continuo de una sola pista (la clave de un `:fx`, `:gain`, `:pan`, un
  envío o la tabla de un sintetizador), que se sabe seguro sin evaluar.
- **En la ventana aparte del editor** (`--split`) es igual: la principal,
  que tiene el motor, hace la comparación y le dice al editor cuándo se
  oye.
- **Lo que tarda**: del paso de la rueda a que el valor sale hacia el
  motor, unos milisegundos (lo que tarda una evaluación); con un
  deslizamiento continuo, hasta 50 ms más (20 evaluaciones por segundo).
  Después, el motor llega al 90 % del cambio en unos 35 ms, más lo que
  tarda la salida de audio (el bloque y el búfer de PipeWire, unos 20 ms).
  Mientras dura el gesto, evaluar cuesta unos 12 puntos de un núcleo; sin
  gesto, nada.

**Modo vim.** Con `modo = "vim"` en `[editor]` (o «Modo vim» en la paleta,
para la sesión), el editor tiene dos modos, que se ven en su borde
(`NORMAL`, `INSERT`). Empieza en Normal, donde las letras son órdenes:

| En Normal | Qué hace |
| --- | --- |
| `h` `j` `k` `l` | Izquierda, abajo, arriba, derecha (sin pasar de línea con `h` y `l`) |
| `w` `b` `e` | Palabra siguiente, anterior, final de la palabra |
| `0` `$` | Principio y final de la línea |
| `gg` `G` | Principio y final del texto |
| `i` `a` | Insert antes o después del cursor |
| `I` `A` | Insert al principio (tras la sangría) o al final de la línea |
| `o` `O` | Una línea nueva debajo o encima, en Insert |
| `x` | Borra el carácter del cursor (y lo copia) |
| `dd` `yy` | Borra o copia la línea entera |
| `p` `P` | Pega detrás o delante (una línea copiada, debajo o encima) |
| `u` Ctrl-R | Deshacer y rehacer |
| `/` `n` `N` | Buscar (como Ctrl-F), la siguiente y la anterior |
| `:w` | Guarda y carga (como Ctrl-S) |

En Insert se escribe como siempre (con el autocompletado y las
plantillas). **Esc sigue llevando al modo tocar**, también desde Insert:
para volver a Normal se escriben **`jk`** seguidas (la `j` no se queda).
Se cambian con `salir_insert = "fd"` en `[editor]`. Ctrl-[ no sirve: la
terminal lo manda igual que Esc. Los atajos (Ctrl-S, Ctrl-Espacio, F1, Alt-G,
F6/F7...) funcionan en los dos modos. Es la fase 1: sin cuentas (`3j`),
operadores con movimientos (`dw`, `cw`), Visual, `.`, macros, registros,
marcas ni `:s`.

### El ratón, de un vistazo

Si la terminal lo manda (dentro de tmux, `set -g mouse on`) y `[editor]
raton` está encendido (por defecto), el ratón sirve en todos los paneles
que se editan o se tocan; en los demás, un clic les da el foco. Nada suena ni se escribe en el código
por un clic suelto: lo que escribe es la línea de órdenes que abre el
segundo clic, como con Enter.

| Dónde | Qué hace | Más |
| --- | --- | --- |
| Editor | clic mueve el cursor, arrastrar selecciona, la rueda desplaza sin mover el cursor (Shift y la rueda, o la horizontal, de lado), las barras se arrastran (`barras`); arrastrar su borde de arriba cambia su alto; flotante, arrastrar su título lo mueve y sus bordes de abajo y de la derecha, su tamaño | [Editor](#editor), [El editor abajo](#el-editor-abajo-maximizado-o-flotante) |
| Explorador de archivos | clic elige, clic en el icono de una carpeta la abre o la cierra, dos clics abren, la rueda recorre, arrastrar su borde derecho cambia el ancho | [El explorador de archivos](#el-explorador-de-archivos) |
| Vista del sample | arrastrar un borde mueve el inicio o el final de ese corte sin tocar a los demás, arrastrar dentro de un corte lo mueve entero, Alt o Ctrl y arrastrar mueve la marca con los vecinos; clic lo elige y suena, clic derecho pone o quita un corte, la rueda acerca y aleja; se escribe en el código (Ctrl-S lo guarda) | [Modo tocar](#modo-tocar-esc) |
| Piano roll | clic pone una nota, arrastrar la mueve o la alarga, clic derecho la borra; nunca suena | [Piano roll](#piano-roll) |
| Lanes de automatización | clic añade un punto, arrastrar lo mueve, clic derecho lo borra; armado el touch, arrastrar en vertical graba | [Automatizar con lanes](#automatizar-con-lanes) |
| Tracker | clic en el nombre elige la pista y el clic derecho la silencia (`m`); clic en una celda pone ahí el cursor de edición y otro clic en ella abre sus efectos (Enter); con el cursor, la rueda lo sube y lo baja | [Editar los efectos de un paso](#editar-los-efectos-de-un-paso-desde-el-tracker) |
| Vista de ocupación | clic en el nombre elige la pista y el clic derecho la silencia; clic en una celda pone ahí el cursor para rellenar y otro clic en ella abre `rellenar` (Enter); la rueda mueve el cursor de pista en pista y Shift y la rueda, de paso en paso | [Vista de ocupación](#vista-de-ocupación) |
| Mezclador | clic en una tira elige la pista (y le da el foco al mezclador); en su `M`, mute, y en su `S`, solo, en vivo | [El editor en su propia ventana](#el-editor-en-su-propia-ventana) |
| Pestañas | clic en una la elige | [La pantalla](#la-pantalla-tamaños-pestañas-foco-y-menús) |
| Barra de menús | clic en un nombre lo abre o lo cierra, en una fila con `▸` abre su submenú, en una entrada la ejecuta, la rueda elige; un clic fuera lo cierra | [La pantalla](#la-pantalla-tamaños-pestañas-foco-y-menús) |
| Efectos, scope, espectro | clic les da el foco | [La pantalla](#la-pantalla-tamaños-pestañas-foco-y-menús) |

Con la paleta o la línea de órdenes abiertas encima, el ratón no hace
nada. Shift y arrastrar (Alt en algunas
terminales) sigue seleccionando texto para copiar con la terminal.

> **Usado en el tutorial:** [paso 6, Efectos en un solo corte](PRIMERA-CANCION.md#paso-6-efectos-en-un-solo-corte) · [paso 7, Efectos de pista y automatización](PRIMERA-CANCION.md#paso-7-efectos-de-pista-y-automatización) · [paso 12, Variación y estructura](PRIMERA-CANCION.md#paso-12-variación-y-estructura).

### Resaltado de sintaxis

El código del editor se colorea según una paleta: palabras clave,
números, cadenas, comentarios, las funciones y los parámetros que conoce
la API (distintos de tus funciones y de la librería de Lua) y, dentro de
las cadenas de `steps("...")` y `melody("...")`, cada parte de la
notación. Así se ve de un vistazo qué es cada cosa, y si un paso no sale
de color es que la notación no lo entiende.

```
bpm(170) -- tempo
│   │    └ comentario (en cursiva)
│   └ numero
└ funcion_api
local amen = sample("amen.wav"):slice(8)
│     │    │ │      │          │└ funcion_api (método)
│     │    │ │      │          └ separador
│     │    │ │      └ cadena
│     │    │ └ funcion_api
│     │    └ operador
│     └ definicion
└ palabra_clave (en negrita)
track("d", amen):steps("1 . 3! kick x{lp=800} 2^7 _")
                        │ │ ││ │     │         │  └ legato
                        │ │ ││ │     │         └ modificador
                        │ │ ││ │     └ efecto_paso (800: numero)
                        │ │ ││ └ corte (etiqueta)
                        │ │ │└ acento
                        │ │ └ corte
                        │ └ silencio
                        └ corte
  :fx("filter", { cutoff = 3000, mio = 1 })
                  │              └ clave (no)
                  └ parametro (lo conoce el registro)
track("b", sh101{}):melody("c3 eb3! . c+e+g")
           │                │  │       └ modificador (acorde)
           │                │  └ nota
           │                └ nota
           └ funcion_api
```

Qué es de la API y qué parámetro conoce lo dice el registro de la API
(el mismo de la sección 4), no una lista aparte: un método solo cuenta como
de la API tras `:` (`t:steps(...)`), así que una función tuya que se llame
`steps` sale con el color de tus funciones. Cada paso de la notación se
lee con el mismo lector que la carga: lo que sale en color es lo que se
cargaría. Una cadena que no es el argumento de `steps`, `melody`, `arp`,
`rotate`, `mutate`, `shuffle` o `reverse_pattern` es una cadena normal.

**Las paletas.** `[editor] paleta` elige una:

- **`oscura`** (la de siempre): colores de la paleta de 256 que ya usa la
  interfaz (el celeste del acento en la API, el rosa y el amarillo del
  resaltado en vivo en la notación y los números) sobre el fondo de la
  terminal; en 256 colores se ve exactamente igual que en truecolor.
- **`clara`**: colores oscuros sobre un fondo claro que pinta ella misma en
  el editor (`#fafafa`, texto `#262626`), para que se lea aunque la
  terminal sea oscura.
- **`contraste`**: alto contraste, colores vivos sobre negro, todos a 7:1 o
  más.
- **`catppuccin-latte`** (clara) y **`catppuccin-frappe`** (oscura): los
  colores oficiales de [Catppuccin](https://github.com/catppuccin/catppuccin)
  (licencia MIT), sin tocar, con su fondo `base` y también los colores
  del propio editor: números de línea, la línea actual (`surface0`, la
  fila entera), el cursor (`rosewater`), la selección (`surface2`), la
  búsqueda (sobre `yellow`) y las marcas del linter (errores `red`
  subrayados, avisos `yellow`, pistas `teal`).

Todos los colores de `oscura`, `clara` y `contraste` se leen sobre su
fondo con un contraste de 4,5:1 o más (el mínimo de WCAG para texto
normal; un test lo comprueba). Frappé también, salvo el silencio de la
notación (3,65:1, apagado a propósito). **Latte no llega con sus colores
oficiales**: sus acentos son claros y, de los 26, solo `mauve`, `red`,
`text` y `subtext1` pasan de 4,5:1 sobre su fondo (`blue` se queda en
4,34; `green` en 2,96; `yellow` en 2,31). Se han dejado los oficiales
(si no, dejaría de ser Catppuccin y las clases se confundirían) y cada
contraste está en la tabla de abajo; los comentarios van en `subtext1`
(5,53:1) en vez de `overlay2` (3,49:1), y los números de línea en
`overlay2`. Si quieres un Latte más legible, cambia las clases que te
cuesten en `[colores.sintaxis]`.
Las variables no llevan color: el texto de siempre, menos ruido.

**Cambiar de paleta sin reiniciar**: Ver › Editor › «Paleta del editor:
la siguiente» (o en la paleta, F1) pasa a la siguiente en la sesión, en
el editor de la ventana principal y en la ventana aparte (cada una lee
su propia configuración); `config.toml` no cambia.

**El fondo propio.** `clara`, `contraste` y las de Catppuccin pintan su
fondo en todo el editor: el margen de los números, las líneas vacías y
las de los avisos, sin huecos con el fondo de la terminal. No se puede
saber de forma fiable de qué color es el fondo de la terminal, y unos
colores pensados para un fondo claro (Latte) no se leen sobre uno oscuro.
`[editor] fondo = "terminal"` deja el de la terminal (por ejemplo, si
usas Frappé en una terminal ya con el fondo de Catppuccin); con Latte o
con `clara` se avisa al arrancar y al pasar a ella, porque hace falta el
de la paleta. El resto de la interfaz (mezclador, tracker, onda,
cabecera) no cambia de colores con la paleta.

**Colores sueltos.** `[colores.sintaxis]` cambia el color de una clase (o
`fondo` y `texto`, el fondo y el texto del editor) sobre la paleta elegida,
en `#rrggbb`, con un nombre de los 16 (`cyan`, `lightred`...) o con un
número de la paleta de 256. Las claves de `[colores]` de siempre no
cambian, y una configuración sin nada de esto sigue igual, con la paleta
oscura.

```toml
[editor]
paleta = "catppuccin-frappe" # o "oscura", "clara", "contraste", "catppuccin-latte"
fondo = "paleta"             # o "terminal" (con Latte, no: no se lee)
sintaxis_colores = "auto"    # o "truecolor", "256", "16"
sintaxis_cursiva = false     # si tu terminal dibuja mal la cursiva
sintaxis_negrita = true      # palabras clave en negrita

[colores.sintaxis]
comentario = "#6c6c6c"
funcion_api = "lightcyan"
nota = 213
```

<!-- sintaxis:inicio (generado desde tui/src/syntax.rs) -->

| Clase | Qué es | `oscura` | `clara` | `contraste` | 16 colores (`oscura`) |
| --- | --- | --- | --- | --- | --- |
| `palabra_clave` | palabras clave: `local`, `function`, `if`, `for`, `return`, `end`, `and`… | `#d787ff` (negrita) | `#8700af` (negrita) | `#ffff00` (negrita) | lightmagenta |
| `constante` | `true`, `false` y `nil` | `#ff875f` | `#af0000` | `#ff8700` | lightred |
| `comentario` | comentarios: `-- …` y `--[[ … ]]` (también con niveles, `--[==[ … ]==]`) | `#8a8a8a` (cursiva) | `#6c6c6c` (cursiva) | `#bcbcbc` (cursiva) | darkgray |
| `cadena` | cadenas: `"…"`, `'…'` y `[[ … ]]` (que pueden ocupar varias líneas) | `#afd787` | `#005f00` | `#00ff00` | green |
| `numero` | números: `120`, `0.5`, `1e-3`, `0xff` | `#ffd75f` | `#875f00` | `#00ffff` | yellow |
| `operador` | operadores: `+ - * / % ^ # == ~= <= >= .. =`… | `#bcbcbc` | `#444444` | `#ffffff` | gray |
| `separador` | separadores: `, ; . :` | `#a8a8a8` | `#585858` | `#ffffff` | gray |
| `delimitador` | paréntesis, corchetes y llaves | `#d0d0d0` | `#303030` | `#ffffff` | white |
| `funcion_api` | funciones y métodos de la API (`track`, `:steps`, `:fx`, `sh101`…), según el registro | `#5fd7ff` | `#005f87` | `#5fffff` | lightcyan |
| `funcion` | llamadas a otras funciones (las tuyas) | `#87afff` | `#0000af` | `#87d7ff` | lightblue |
| `biblioteca` | la librería de Lua: `print`, `pairs`, `math`, `string.format`… | `#5fafaf` | `#005f5f` | `#afafff` | cyan |
| `parametro` | claves de las tablas de opciones que el registro conoce (`cutoff = 800`) | `#ffaf87` | `#af005f` | `#ffaf00` | lightyellow |
| `clave` | otras claves de una tabla | `#d7d7af` | `#875f5f` | `#ffd7af` | gray |
| `definicion` | nombres que se definen: tras `local`, `function` y `for`, y los parámetros | `#87d7af` | `#5f0087` | `#d7ffd7` | lightgreen |
| `variable` | los demás nombres (sin color en las paletas incluidas) | el del texto | el del texto | el del texto | el del texto |
| `nota` | notación: notas y grados (`c3`, `eb2`, `5`) | `#ff87d7` | `#870087` | `#ff87ff` | lightmagenta |
| `silencio` | notación: silencio (`.`) | `#949494` | `#6c6c6c` | `#d0d0d0` | darkgray |
| `acento` | notación: accent (`!`) | `#ffaf5f` | `#d70000` | `#ff5f5f` | lightred |
| `legato` | notación: slide (`/`) y alargar el golpe (`_`) | `#87d7ff` | `#005faf` | `#87ffff` | lightcyan |
| `corte` | notación: el corte (`3`, `x`, una etiqueta) | `#d7ff87` | `#5f5f00` | `#ffff87` | lightgreen |
| `efecto_paso` | notación: efectos del paso entre llaves (`{lp=800}`) | `#af87ff` | `#5f00af` | `#d7afff` | magenta |
| `modificador` | notación: los demás sufijos (`'`, `^7`, `@0.5`, `r4`, `~800`) y el `+` de los acordes | `#d7af87` | `#5f5f87` | `#ffd787` | yellow |
| `invalido` | lo que Lua no entiende: un número mal escrito (`3..4`) o un carácter suelto (`$`) | `#ff5f5f` (subrayado) | `#d70000` (subrayado) | `#ff5f5f` (subrayado) | red |

Fondo de `oscura`: el de la terminal.
Fondo de `clara`: `#fafafa`.
Fondo de `contraste`: `#000000`.

Las de **Catppuccin** (colores oficiales, con su nombre; el contraste, sobre su `base` en truecolor, y con ⚠ si no llega a 4,5:1):

| Clase | `catppuccin-latte` | `catppuccin-frappe` |
| --- | --- | --- |
| `palabra_clave` | mauve `#8839ef` 4,79:1 (negrita) | mauve `#ca9ee6` 5,60:1 (negrita) |
| `constante` | peach `#fe640b` 2,64:1 ⚠ | peach `#ef9f76` 5,80:1 |
| `comentario` | subtext1 `#5c5f77` 5,53:1 (cursiva) | overlay2 `#949cbb` 4,53:1 (cursiva) |
| `cadena` | green `#40a02b` 2,96:1 ⚠ | green `#a6d189` 7,10:1 |
| `numero` | peach `#fe640b` 2,64:1 ⚠ | peach `#ef9f76` 5,80:1 |
| `operador` | sky `#04a5e5` 2,47:1 ⚠ | sky `#99d1db` 7,33:1 |
| `separador` | sky `#04a5e5` 2,47:1 ⚠ | sky `#99d1db` 7,33:1 |
| `delimitador` | overlay2 `#7c7f93` 3,49:1 ⚠ | overlay2 `#949cbb` 4,53:1 |
| `funcion_api` | blue `#1e66f5` 4,34:1 ⚠ | blue `#8caaee` 5,34:1 |
| `funcion` | text `#4c4f69` 7,06:1 | text `#c6d0f5` 8,06:1 |
| `biblioteca` | pink `#ea76cb` 2,34:1 ⚠ | pink `#f4b8e4` 7,52:1 |
| `parametro` | lavender `#7287fd` 2,81:1 ⚠ | lavender `#babbf1` 6,72:1 |
| `clave` | flamingo `#dd7878` 2,64:1 ⚠ | flamingo `#eebebe` 7,47:1 |
| `definicion` | maroon `#e64553` 3,48:1 ⚠ | maroon `#ea999c` 5,59:1 |
| `variable` | el del texto (`text`) | el del texto (`text`) |
| `nota` | yellow `#df8e1d` 2,31:1 ⚠ | yellow `#e5c890` 7,62:1 |
| `silencio` | overlay1 `#8c8fa1` 2,83:1 ⚠ | overlay1 `#838ba7` 3,65:1 ⚠ |
| `acento` | red `#d20f39` 4,80:1 | red `#e78284` 4,65:1 |
| `legato` | teal `#179299` 3,31:1 ⚠ | teal `#81c8be` 6,41:1 |
| `corte` | pink `#ea76cb` 2,34:1 ⚠ | pink `#f4b8e4` 7,52:1 |
| `efecto_paso` | sapphire `#209fb5` 2,78:1 ⚠ | sapphire `#85c1dc` 6,25:1 |
| `modificador` | flamingo `#dd7878` 2,64:1 ⚠ | flamingo `#eebebe` 7,47:1 |
| `invalido` | red `#d20f39` 4,80:1 (subrayado) | red `#e78284` 4,65:1 (subrayado) |
| números de línea | overlay2 `#7c7f93` | overlay1 `#838ba7` |
| número de la línea actual | lavender `#7287fd` | lavender `#babbf1` |
| fondo de la línea actual | surface0 `#ccd0da` | surface0 `#414559` |
| cursor | rosewater `#dc8a78` | rosewater `#f2d5cf` |
| fondo de la selección | surface2 `#acb0be` | surface2 `#626880` |
| fondo de la búsqueda | yellow `#df8e1d` | yellow `#e5c890` |
| avisos / pistas del linter | yellow `#df8e1d` | yellow `#e5c890` |
| fondo del editor | base `#eff1f5` | base `#303446` |

<!-- sintaxis:fin -->

**Encima del color de sintaxis**, de más a menos importante: el cursor, la
selección, lo que encuentra la búsqueda (`/` en vim o Ctrl-F), el
[resaltado en vivo](#resaltado-en-vivo) de lo que suena, los errores del
linter y de la notación, la línea del cursor y la pareja del paréntesis.
El color de sintaxis solo cambia el del texto: sobre el fondo apagado de
lo que suena en otra pista, o sobre la selección, se sigue viendo (en la
selección, si se lee sobre su fondo; si no, el texto va en el color de la
terminal).

**La terminal.** Con `sintaxis_colores = "auto"`: truecolor si `COLORTERM`
lo dice, 16 colores con un `TERM` de consola (`linux`, `vt100`...) y 256
en lo demás. En 16 colores, cada paleta tiene sus equivalentes elegidos
para que las palabras clave, los comentarios, las cadenas, los números, la
API y las notas no se confundan, y la API va además en negrita. Con
`NO_COLOR` puesta, en ASCII (`[interfaz] ascii`, o un `LANG` sin UTF-8) o
con `[editor] sintaxis = false`, el código sale sin colores de sintaxis,
como antes. La ventana aparte del editor (`--split`) lee su propia
configuración: si su terminal tiene otros colores, se adapta a la suya.

**Lo que cuesta.** Cada línea se lee una vez y se guarda; al escribir se
vuelve a leer solo la línea que cambia (y las de debajo si abres o cierras
una cadena larga o un comentario de bloque, hasta donde vuelve a quedar
como estaba), y solo hasta la última a la vista. Sin escribir no se lee
nada. Una línea larguísima se lee hasta la columna 4096: lo que sigue
queda sin color.

**Límites.** Se lee línea a línea, sin entender el programa entero: una
función tuya que tape una global de la API (`local function track() ...
end`) sigue saliendo con el color de la API en sus llamadas; una cadena
entre comillas sin cerrar llega solo hasta el final de su línea (como dice
Lua), y una cadena larga (`[[`) o un comentario de bloque sin cerrar
colorean hasta el final del texto, que es lo que leería Lua.

### Resaltado en vivo

Con el secuenciador en marcha, el paso de cada `steps("...")` que se oye
se resalta en el propio código, con el color de fondo de su pista (como en
Strudel). La pista seleccionada (Ctrl-O) va con el color entero y el texto
en negro y negrita; las demás, con su color apagado. Un `_` deja resaltado
el golpe que alarga mientras dura, y un retrigger (`2r4`) o un acorde se
resaltan enteros todo su paso. Los silencios (`.`) no se resaltan.

- Sigue a lo que se oye, no a lo que calcula el motor: descuenta la
  latencia de la salida de audio.
- Solo mientras el texto del editor es el de la última carga buena: al
  escribir algo deja de resaltar hasta que se carga (o se deshace el
  cambio). Tras cargar, empieza en el compás siguiente, cuando entra lo
  nuevo.
- Se resalta lo escrito tal cual en el código: la cadena de `steps`,
  `melody` o `c:steps` dentro de `every` (también en una variable:
  `local p = "..."` con `:steps(p)`, si no hay otra cadena igual). Con
  `every`, `fill` y `chance`, el paso del patrón escrito en esa posición.
  Lo que sale de una función (`euclid`, `rotate`, `mutate`, `shuffle`,
  `reverse_pattern`) o de juntar cadenas no está escrito: esa pista no se
  resalta.
- Varias pistas en la misma línea, cada una con su color; si dos marcan
  el mismo texto (una cadena compartida), manda la seleccionada y, si no,
  la definida antes.
- Con el editor en su propia ventana (`--split`) también se ve: lo calcula
  la principal y se lo manda al editor. Las dos ventanas tienen que ser de
  la misma versión del programa.

«Resaltado en vivo» en la paleta (F1) lo apaga y lo enciende. En
`config.toml` (ver «Configuración»), la sección `[resaltado]`:

```toml
[resaltado]
activo = true                      # encendido al arrancar
estilo = "fondo"                   # o "subrayado", o "invertido"
colores = ["#ff5faf", "#5fd7ff"]   # uno por pista (si hay menos, se repiten)
retardo_ms = 0                     # ms de más si se ve antes de oírse
```

Con `subrayado`, el token se subraya en el color de su pista (y la
seleccionada lleva también el texto de ese color, en negrita); con
`invertido`, el color de la pista hace de fondo y el del fondo, de texto.
Un recuadro alrededor del token no se puede dibujar en una terminal (cada
celda es un carácter), así que no hay ese estilo. `retardo_ms` sirve si
la salida de audio dice menos latencia de la que tiene (Bluetooth, una
tarjeta externa): el resaltado se adelanta a lo que se oye. Con el editor
en su ventana, cuentan el `retardo_ms` de la principal y el «Resaltado en
vivo» de cada ventana.

> **Usado en el tutorial:** [paso 6, Efectos en un solo corte](PRIMERA-CANCION.md#paso-6-efectos-en-un-solo-corte).

### Vista de ocupación

Para ver los huecos entre pistas (breakcore, dos sonidos que se alternan):
F1 «Vista de ocupación» abre un panel con una fila por pista y una
columna por paso, y debajo `Σ`, cuántas pistas suenan en cada paso. Los
pasos donde no suena ninguna salen en `Σ` como `0`, sobre el color de los
huecos.

```
┌ ocupación · compás 0 · 7 huecos ──────┐
│      0       :       :       :        │
│drums █ · ▓ · █ · 4 · █ · ▒ · ░ ─ ─ ·  │
│kick  █ · · · × · · · █ · · · × · · ·  │
│Σ     2 0 1 0 1 0 1 0 2 0 1 0 1 1 1 0  │
└───────────────────────────────────────┘
```

- **Lo que va a sonar, no el texto**: se lee del secuenciador, con
  `every`, `fill` y `chance` ya aplicados (los dados de `chance` se tiran
  al cargar), así que `euclid`, `rotate` o una cadena hecha a trozos se
  ven igual que un patrón escrito a mano.
- **Varias longitudes y vueltas**: la página dura lo que tardan todas las
  pistas en volver a coincidir (una de `:length(12)` con otra de 16, 48
  pasos), como mucho 4 compases; si no, un compás. Arriba, el número de
  cada compás y `:` en cada tiempo. La página que se ve es la que suena, y
  pasa a la siguiente sola.
- **El paso que se oye**: `▼` arriba y su columna sobre el color del paso
  que suena, con la misma sincronía que el resaltado en vivo (descuenta la
  latencia de la salida y `[resaltado] retardo_ms`).
- **Cada celda**: el sombreado dice el volumen del golpe (`@`): `░` hasta
  0,3, `▒` hasta 0,6, `▓` hasta 0,9 y `█` más. Un retrigger (`2r4`) es la
  cifra de sus partes (`4`). `─` sigue una nota alargada con `_` (cuenta
  como sonando). `×` es un golpe del patrón que en esta vuelta no suena
  (`chance(p, "mute")` o un `every` que lo quita) y no cuenta. `·` es un
  silencio. La cola de un corte que sigue sonando después de su paso no se
  pinta: la vista es de golpes.
- **Mute y solo**: la pista que no se oye sale apagada y no cuenta en `Σ`.
- Cada pista va en su color del resaltado en vivo (`[resaltado] colores`).
  Si no cabe a dos celdas por paso, va a una; si ni así, se desplaza
  siguiendo el paso que se oye, y el título dice qué pasos se ven. Si no
  caben todas las pistas, las de alrededor de la seleccionada.

**Rellenar un hueco**: F1 «Rellenar un hueco desde la vista de
ocupación» abre la vista con un cursor (invertido) en el primer hueco de
la pista seleccionada. ←→ cambia de paso, ↑↓ de pista (la pista que se
elige es la que va a sonar en el hueco), Tab salta al hueco siguiente y
Esc sale. Con el ratón, un clic en una celda pone ahí el cursor (también
sin abrirlo antes desde la paleta), otro clic en la misma hace lo de
Enter, y la rueda lo mueve (Shift y la rueda, de paso en paso). Sobre un silencio, Enter abre la línea de órdenes con
`rellenar` y el golpe anterior de esa pista tal como está escrito (sin sus
efectos de paso); se cambia por el que se quiera (`2`, `1@0.5`, `kick'`,
`3r2{lp=800}`...) y Enter lo escribe en el `.` de ese paso del código,
sin tocar nada más del texto, y carga (entra al compás siguiente). Ctrl-Z
lo deshace de una vez. Con el editor en su ventana, el cursor está en la
principal y el cambio llega al editor como un paso de deshacer.

No se rellena, y la línea de estado dice por qué: un paso que ya suena
(para cambiarlo, el tracker), uno que sigue una nota alargada (`_`) o
con un golpe que `chance` o `every` quitan en esta vuelta (`×`), un paso
que no está escrito tal cual (`euclid`, `rotate`, una cadena hecha a
trozos), las pistas de instrumento, sintetizador o granos (sus pasos son
notas: se escriben en el código), un corte que la pista no tiene y un
texto distinto del cargado (carga antes con Ctrl-L). Con `every`, se
escribe en la cadena de la vuelta que se ve (la de `c:steps("...")` si la
escribe), y cambia en todas las vueltas que la usan.

**Sugerencias de relleno**: F1 «Sugerir rellenos de huecos» propone
hasta 4 huecos de la página que se ve y qué golpe de qué pista iría en
cada uno, en líneas debajo de `Σ` (`→ compás 0 paso 14: drums «2» ·
alterna con kick, sin choque medido`), con el hueco y la celda sobre el
color de las sugerencias. Es solo texto: no escribe nada ni se calcula
solo; para escribir una, «Rellenar un hueco» con el cursor en ese paso
(propone el mismo golpe). Otra carga las borra. El criterio, para cada
hueco y cada pista que se pueda rellenar ahí (cuanto menos, mejor):

- el choque de frecuencia más fuerte con las pistas que suenan en el paso
  de antes y el de después, si se ha hecho el análisis de choques de lo
  que suena (F1 «Choques de frecuencia»): así no se pone un golpe en el
  mismo rango de frecuencias que el de al lado;
- medio punto si la pista ya suena en un paso vecino (que los sonidos se
  alternen);
- un poco por lo llena que esté la pista en la página (mejor la que tiene
  sitio).

En cada hueco gana la pista de menos puntuación, con el golpe anterior de
esa pista; se enseñan los 4 huecos con menos (a igualdad, los primeros),
en orden.

Va en su pestaña (que se elige al abrirla y crece hasta verse entera,
apretando la onda y luego el tracker); con el editor en su ventana
(`--split`), en la de la principal. Alt-9 la abre con su cursor. Desde la ventana del editor, F1 «Vista de
ocupación» la abre y la cierra en la principal. En `config.toml`:

```toml
[ocupacion]
visible = true        # abierta al arrancar (por defecto, no)

[colores]
hueco = "#5f0000"     # fondo de los pasos donde no suena nada
sugerencia = "#005f00" # fondo de los huecos que se sugiere rellenar
```

> **Usado en el tutorial:** [paso 12, Variación y estructura](PRIMERA-CANCION.md#paso-12-variación-y-estructura).

### Piano roll

La pista seleccionada en una cuadrícula: el tono en vertical y los pasos
en horizontal. F1 «Piano roll» lo enseña o lo oculta (en el sitio del
sample y del tracker; con el editor en su ventana, en el de la onda
grande) y F1 «Editar en el piano roll», o un clic encima, le da las
teclas. Cada cambio se escribe en el código Lua, en los caracteres de los
pasos que toca y en nada más, como un solo paso de deshacer, y se carga
como Ctrl-L: entra en el compás siguiente.

```
┌ piano roll · bajo · instrumento · 16 pasos · A minor · auto 1/32 ───┐
│     1       : ▼     :       :                                       │
│E3   ┆             ██            ██                                  │
│C3   ┆       ██━━                ██                                  │
│A2   ██━━  ██                ██                                      │
│G2   ┆               ██━━━━━━                                        │
│C3 · vuelta 1 paso 5: «c3»                              rejilla 1/16 │
└─────────────────────────────────────────────────────────────────────┘
```

**Qué se ve.** Lo que va a sonar, leído del secuenciador, como en la
vista de ocupación:

- En un instrumento, un sintetizador o una pista con `melody()`, una fila
  por nota, con su nombre (`C4` es el do central). En una pista de cortes,
  una fila por corte, con su etiqueta si la tiene.
- Cada nota es un bloque: la cabeza dice el volumen (`█▓▒░` por su `@`)
  o lleva una marca (la cifra de su retrigger, `◂` reverse, `▴`/`▾` el
  pitch de un corte, `!` accent, `/` slide), y `━` lo que dura con `_`.
  Las notas de un acorde se apilan en el mismo paso.
- Con `key()`, las filas de la escala y las de la tónica tienen otro fondo
  (`roll_escala`, `roll_tonica`), y una nota fuera de la escala va en otro
  color (`roll_fuera`). Cuenta `transpose()`: se ve lo que suena. Sin
  `key()`, se marcan las filas de los do.
- Varias vueltas (`every`, `chance`, `fill`, `:length(n)` distintos): el
  ciclo entero, una vuelta detrás de otra (`v2` arriba donde empieza cada
  una, si no dura un compás). Lo que una vuelta cambia respecto al patrón
  escrito va en cursiva (`roll_variacion`); un golpe que esa vuelta quita,
  `×`. Lo generado (`euclid`, `rotate`, `mutate`, `shuffle`, una cadena
  hecha a trozos) se ve tal como sonará, en otro color (`roll_generado`).
- `▼` y la columna del paso que se oye, con la misma sincronía que el
  resaltado en vivo.
- **Zoom**: `auto` (por defecto) elige el más detallado con el que cabe el
  ciclo; a mano, `1/32` (dos columnas por paso), `1/16` (una), `1/8` (dos
  pasos por columna) o `1/4` (cuatro), con cuadrantes (`▌▐▘▗`...) para no
  perder qué paso suena. Si la tesitura no cabe a una fila por semitono,
  cada fila lleva dos (`▀` la de arriba, `▄` la de abajo; el nombre dice
  cuál es la natural: `C4▄`). La vista sigue al cursor y se ajusta sola a
  la tesitura de la pista.

**Teclas** (con el cursor del piano roll):

| Tecla | Hace |
| --- | --- |
| ← → ↑ ↓ | mueve el cursor (en el tiempo, lo que diga la rejilla) |
| RePág, AvPág, Inicio, Fin | una octava arriba o abajo; principio o final del ciclo |
| Shift-← →, `s` | selecciona pasos (con `s`, las flechas la alargan; `s` o Esc la quitan) |
| Enter, `i` | pone una nota en el cursor; sobre otra del mismo paso, la añade al acorde |
| Supr, Retroceso, `x` | quita la nota (de un acorde, solo esa) y sus `_` |
| `+` `-` | un semitono arriba o abajo (en cortes: el corte de al lado) |
| `>` `<` | una octava (en cortes: `^` ±12) |
| `]` `[` | un paso más o menos (`_`) |
| `.` `,` | mueve la nota, o la selección, lo que diga la rejilla |
| `V` `v` | volumen (`@`) ±0,1 |
| `d` | duplica la selección (o la nota) justo detrás, sobre silencios |
| Espacio, `p` | la preescucha de la nota del cursor (en un hueco, la de esa fila) |
| `g`, `G` | enciende o apaga la rejilla; la siguiente (1/16, 1/8, 1/4, 1/2, 1/1) |
| `z`, `Z` | más o menos zoom (deja de ser `auto`); `f` ajusta la vista a la tesitura |
| Tab, Shift-Tab | a la nota siguiente o la anterior |
| Esc | suelta las teclas (el piano roll se sigue viendo) |

Con la selección, `+` `-` `>` `<` transponen todas las notas que empiezan
en ella y `,` `.` las mueven juntas. Deshacer, rehacer, cargar, marcha,
cue, la pista siguiente (Ctrl-O) y el pánico siguen funcionando. Las
teclas se cambian en `[roll.teclas]` (ver «Configuración»).

**Ratón** (si la terminal lo manda y `[editor] raton` está encendido): un
clic en un hueco pone una nota; agarrar una nota por la cabeza y
arrastrarla la mueve (de tono y de paso, a la rejilla); agarrarla por
cualquier otro de sus pasos y arrastrar la alarga o la acorta; el clic
derecho la quita; la rueda sube y baja la vista; Shift y la rueda, a los
lados; Ctrl y la rueda, el zoom. El cambio se escribe al soltar. Para
alargar con el ratón una nota de un solo paso, el zoom `1/32` o `]`.

**Nada suena por moverlo.** Ni las teclas que mueven, alargan o
transponen ni el ratón disparan sonido: solo la preescucha (Espacio). Con
`[roll] escuchar_al_insertar = true`, también suena la nota que se pone
con el teclado. El pánico (F12) corta la preescucha.

**Cómo se escribe.** En `melody()`, por su nombre (`c3`, `f#4`), con el
estilo del token (mayúsculas, bemoles) y sin octava si no la llevaba y
sigue en la de la raíz; un grado sigue siendo un grado si la nota nueva es
de la escala (`3` → `4`), y si no, va por su nombre. En `steps()` de un
instrumento, `^` en semitonos sobre la raíz (`1^7`, y los acordes
`1^0^4^7`); en una pista de cortes, el número del corte o su etiqueta. Los
demás sufijos del token (`r4`, `'`, `{lp=800}`...) no cambian, y nada más
del texto se mueve: ni los comentarios ni la sangría.

```lua
local piano = sample("amen.wav"):instrument({ root = "C4" })
track("bajo", piano)
  :melody("c2 _ . c2  eb2 _ . g2  f2 _ _ _  c2 . eb2+g2 .")
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 3 .  2 . 3r4 .  1' . 3 .  2 . 3^7 .")
```

**Qué no se edita, y por qué** (lo dice la línea de estado del panel): un
texto distinto del cargado (carga antes con Ctrl-L); lo que no está
escrito tal cual (`euclid`, `rotate`, `mutate`, `shuffle`, una cadena
hecha a trozos o en varias líneas); una vuelta que `every`, `chance` o
`fill` cambian (se edita la vuelta escrita, o el código); un golpe que
`chance` o `every` quitan en esa vuelta; una cadena que comparten dos
pistas (`local p = "..."` en las dos); y una pista congelada. Con `every`
y `c:melody("...")`, cada vuelta se escribe en su cadena; las vueltas que
usan la misma cadena cambian juntas. Una nota no cruza el final de su
vuelta (cada vuelta es su texto).

**Errores típicos:**

- *«ahí ya hay una nota»*: mover o duplicar solo escribe sobre silencios
  (`.`); quita o mueve antes lo que estorba.
- *«ese paso alarga la nota de antes»*: el paso es un `_`; acorta la nota
  con `[` o pon la nueva en un silencio.
- *«queda a más de ±36 semitonos de la raíz»*: el instrumento no llega;
  cambia su `root` o la octava.
- *«un acorde tiene como mucho 4 notas»*.
- En una pista de cortes cada paso es un golpe: un acorde no tiene
  sentido, y `+` `-` cambian de corte.

**En su ventana.** F1 «Abrir el piano roll en su ventana» lo saca a una
terminal nueva (`[roll] terminal` o, si no, `[editor] terminal`, detrás
`tui --window-roll <script>`), unida a la principal por un socket privado
(solo del usuario), como el panel de dispositivos. Esa ventana no evalúa
el script ni suena: manda las teclas y el ratón a la principal y dibuja lo
que ella le devuelve, así que el editor, en la principal o en su ventana,
ve cada cambio como un paso de deshacer. Si escribes en el editor sin
cargar, el piano roll deja de editar hasta que cargas. F1 «Volver a meter
el piano roll en la principal» lo devuelve; Ctrl-Q cierra su ventana (la
principal sigue). Las dos tienen que ser de la misma versión del programa.
Si la terminal no se puede lanzar, se queda en la principal y la línea de
estado dice cómo abrirlo a mano.

En `config.toml`, la sección `[roll]` (y `[roll.teclas]`; tablas en
«Configuración»):

```toml
[roll]
visible = false              # enseñarlo al arrancar
zoom = "auto"                # o "1/32", "1/16", "1/8", "1/4"
rejilla = "1/16"             # o "1/8", "1/4", "1/2", "1/1"
ajustar = true               # la rejilla encendida
escuchar_al_insertar = false
terminal = "kitty --class sampler-roll -e"

[roll.teclas]
insertar = ["enter", "n"]
```

> **Usado en el tutorial:** [paso 9, Líneas melódicas](PRIMERA-CANCION.md#paso-9-líneas-melódicas).

#### En vivo: la matriz de solapes

El informe de arriba renderiza la canción aparte; para ver **mientras
suena** dónde se pisan las pistas, F1 «Solapes de frecuencia en vivo»
(también atable en `[teclas] solapes`) abre la pestaña «choques» con lo de
los últimos 4 segundos. La misma acción la quita.

```
┌ choques · en vivo · 4 s ──────────────────────────────────────────┐
│        25      63      160     400     1k      2.5k    6.3k    16k │
│kick      ░░  ░░▒▒▓▓██▓▓░░                                          │
│bajo        ░░▒▒▓▓██▓▓▒▒░░                                          │
│hats                                                ▒▒▓▓██▓▓▒▒      │
│▶ kick × bajo: 63-125 Hz · fuerte 0.78 · kick 2 dB más fuerte · cede bajo │
│  ▸ track("bajo"):sidechain("kick", { mode = "pattern", depth = -9, … })  │
│    track("bajo"):fx("eq", { freq1 = 89, gain1 = -4, q1 = 1 })            │
└────────────────────────────────────────────────────────────────────┘
```

Cómo se lee:

- **Una fila por pista y una columna por banda** (los mismos 30 tercios de
  octava del informe, de 25 Hz a la izquierda a 20 kHz a la derecha; arriba,
  el nombre de una banda de cada cuatro). El sombreado es la energía media
  de la pista en esa banda: `█` desde −15 dBFS, `▓` desde −30, `▒` desde
  −45, `░` desde −60, vacío por debajo (en ASCII, `#`, `+`, `:` y `.`).
- **Los choques, en color**: las celdas de las dos pistas en las bandas en
  que chocan, rojas si es fuerte, amarillas si es medio y del color de
  acento si es leve. El criterio es exactamente el del informe (activa a
  30 dB de su máximo, cercanía hasta 9 dB, desde 0,25), sobre lo que ha
  sonado en los últimos 4 s.
- **Debajo, la lista por gravedad**: cada choque agrupa las bandas seguidas
  de una pareja («kick × bajo: 63-125 Hz»), con su fuerza, cuál suena más
  y cuál cede (la que no manda según `priority()` o, sin ella, la más
  floja). Es la misma lista, con las mismas líneas, que «por gravedad:» al
  principio de `--analyze-masking`.

**Elegir y arreglar.** Con la pestaña recién abierta, el cursor está en
ella: ↑↓ eligen un choque (sus celdas se ven invertidas y la línea de
estado lo resume), ←→ eligen una de sus dos sugerencias y Enter la inserta
en el script, tras la definición de la pista que cede, en un paso de
deshacer y sin guardar ni cargar (como el EQ del informe). Un clic en un
choque o en una celda lo elige; un clic en una sugerencia la inserta. Esc
suelta el panel y las flechas vuelven al editor. Las dos sugerencias:

1. **Sidechain**: la que cede baja con cada golpe de la que manda (por
   patrón; por audio si la que manda está congelada), de 3 a 9 dB según lo
   fuerte del choque y, si el choque está por debajo de 300 Hz, solo en los
   graves (`band`). No se propone si cerraría un círculo.
2. **Recorte de EQ** en el rango, como los del informe.

Qué mira: lo que se oye de cada pista (tras su volumen, pan y mute: una
pista en mute no choca) en una ventana de 50 ms por cuadro (a
`[interfaz] visuales_hz`). Solo cuesta mientras la pestaña se ve: cerrada,
o con otra pestaña delante, el motor no copia nada para ella. Las colas
entran al compás, como las de las visualizaciones, así que tarda hasta un
compás en empezar. Sin nada cargado, o parado, dice que espera audio.

### Vista del sidechain

Para ver cuánto baja una pista cuando otra la empuja: F1 «Vista del
sidechain» abre su pestaña (se puede escribir y tocar con ella abierta)
con cada EQ dinámico y cada compresor de las pistas. La misma acción la
cierra.

```
┌ sidechain ──────────────────────────────────────────────────────┐
│kick · compresor ← sí misma −0.1 dB ░░░░░░░░░░░░░░░░░░░░░░░░░░░   │
│  disparo                                    ▄▁▁▁▁▁▁▁             │
│  reducción ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▄▄▃▃▂▂▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁│
│pad · eq dinámico 1.0 kHz ← kick −8.5 dB ████████████████░░░░░░░   │
│  disparo                                    ▄▁▁▁▁▁▁▁             │
│  reducción ▁▁                               ████████████▇▇▆▆     │
└─────────────────────────────────────────────────────────────────┘
```

- **Quién dispara a quién**: `← kick` es la pista que escucha por
  `sidechain`; `← sí misma`, un compresor o un EQ dinámico sin `sidechain`.
- **Cuánto reduce ahora**, en dB, con una barra hasta el `range` del EQ
  dinámico (24 dB en un compresor). En el color de los avisos mientras
  reduce.
- **Las curvas de los últimos segundos**, la más nueva a la derecha:
  *disparo*, el nivel de la pista que dispara (su pico, tras su volumen),
  y *reducción*, cuánto baja la banda (o la pista, en un compresor). Si una
  bajada empieza tarde o tarda en volver, se ve aquí: toca `attack` y
  `release`. Las curvas empiezan al abrir la vista.
- **Sin espacio**, una línea por efecto con la curva de la reducción al
  lado.

El motor publica la reducción de cada efecto de dinámica con atómicos (la
más alta desde la lectura anterior, como los medidores): mirar no cambia
nada de lo que suena. Los efectos de los grupos (`grupo:fx`) no salen
(todavía).

**Si no sale nada**: «ninguna pista tiene un EQ dinámico ni un compresor»
es eso; si sale pero no reduce, el disparo no pasa del `threshold` (bájalo)
o la pista que dispara no suena en esa banda (el `freq` del EQ dinámico
mira su banda en la pista que dispara).

### Congelar una pista

Una pista terminada que gasta mucha CPU (un sintetizador polifónico, una
cadena de efectos larga, granos) se puede **congelar**: F1 «Congelar la
pista seleccionada» la renderiza y la cambia por el WAV. (No es
`pista:freeze()`, que congela un instante del sample en granos.) Medido: un
`subharm` de 6 voces con distorsión y filtro pasa de un 6,45 % de un
núcleo a un 0,23 %.

- **Qué se graba**: la salida de la pista tras sus efectos y antes de su
  volumen (lo mismo que oye quien la escucha por sidechain), una vuelta de
  la canción entera (lo que tardan todas las pistas y las curvas de la
  suya en repetirse), ya con las colas de la vuelta anterior. Va a
  `congelado/<pista>.wav` en la carpeta de samples, en 32 bits en coma
  flotante (sin perder nada).
- **Qué cambia en el script**: solo se añade al final una línea
  `frozen("drums", "congelado/drums.wav", "3f2a...") -- congelada: F1
  «Descongelar»` y se carga (entra al compás). Tu código de la pista sigue
  ahí, sin tocar.
- **Qué sigue mandando**: su volumen, pan, envíos, mute, solo, curvas de
  mezcla y grupo, que van después del WAV. Lo de dentro (pasos, cortes,
  efectos, instrumento) ya no suena aunque lo cambies; si lo cambias, la
  carga avisa «la pista drums ha cambiado desde que se congeló» (la
  huella del final ya no coincide) y el título del sample dice
  «❄ congelada (ha cambiado)» (en el tracker, la pista sale como `drums❄`).
- **Descongelar**: F1 «Descongelar la pista seleccionada» quita la línea
  `frozen(...)` y el texto queda exactamente como antes. El WAV se queda
  en la carpeta. Ctrl-Z (y Ctrl-S) también la quita.
- **Cómo suena**: si la pista se repite igual cada vuelta, la mezcla
  congelada es la original muestra a muestra desde la segunda vuelta (en
  la primera, lo congelado ya trae las colas de la vuelta anterior). Lo
  que no se repite igual cambia como cambiaría solo de una vuelta a otra:
  la fase libre de un oscilador, el eco de un envío que en la primera
  vuelta recibió otra cosa, un EQ dinámico o un compresor (guardan algo de
  su historia).

**Lo que no se congela, y por qué**: con secciones (cada una suena
distinta) o con `bpm_ramp` (cada vuelta dura distinto), y una pista con
`choke` (sus golpes cortan otras pistas y eso no cabe en un WAV): lo dice
el mensaje y no se toca nada. Con un `lfo` en Hz o una macro dentro, se
congela con un aviso (en Hz no se repite con los compases; la macro queda
con su valor de al cargar). Una pista con `:midi()` congelada no manda
notas. Si el texto no es el cargado, primero Ctrl-S.

**Errores típicos de `frozen()`** (si lo escribes o lo copias a mano):
una pista que no existe («no hay ninguna pista»), un WAV que no está
(«descongélala o vuelve a congelarla»), dos veces la misma pista, o dentro
de `section()`.

## 3. Mini-notación

Un patrón son **16 pasos** (semicorcheas de un compás de 4/4) separados por
espacios. Los espacios de más no cuentan, así que se pueden agrupar por
tiempos.

Cada pista puede tener **otra longitud** con `pista:length(n)` (de 1 a 64
pasos, antes de `:steps()`): sus pasos siguen siendo semicorcheas, pero el
patrón da la vuelta cada `n`. Una pista de 12 pasos contra una de 16 hace
polirritmia (3 contra 4: vuelven a coincidir cada 3 compases) y una de 32
ocupa dos compases. Las vueltas van alineadas con la canción desde que
arranca el secuenciador, así que recargar no las desplaza; los cambios
siguen entrando al empezar un compás.

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("tres", amen):length(12):steps("3 . . 3@0.5  . . 3 .  . 3@0.5 . .")
```

En una pista así, `every`, `fill`, `chance` y `humanize` cuentan vueltas
de su patrón en vez de compases, y el swing sigue cayendo en los
contratiempos de la canción (con una longitud impar, una vuelta empieza en
tiempo y la siguiente a contratiempo). El tracker tiene tantas filas como
la pista más larga y resalta el paso de cada pista; su título dice
`12 pasos` en el resumen de la pista elegida si no es de 16. Exportar la canción
entera dura hasta que todas las pistas vuelven a coincidir (como mucho 256
compases).

| Símbolo | Significado | Ejemplo |
| --- | --- | --- |
| `3` | Corte 3 (se cuenta desde 1) | `3` |
| `.` | Silencio: no dispara nada; lo que sonaba sigue sonando | `.` |
| `_` | Alarga un paso más el golpe de antes: en el modo gate y en los instrumentos, la nota sigue sonando; en one-shot no cambia nada | `1 _ _ _` |
| `x` | Igual que `1` (cómodo con `slice_at`) | `x` |
| `kick` | El corte con esa etiqueta (ver `cortes:name` en la sección 4) | `kick`, `snare` |
| `'` | Reverse: el corte suena del final al principio | `3'` |
| `^n` | Pitch en semitonos (signo y decimales, de -36 a 36). Cambia también la duración | `3^7`, `3^-5`, `3^0.5` |
| `%n` | Pitch en semitonos que **no** cambia la duración: el corte suena transpuesto y dura lo mismo (granos alineados; bien hasta ±12, más allá avisa). Va en vez del primer `^`; detrás pueden ir las notas de un acorde | `3%7`, `3%-12`, `1%0^4^7` |
| `^a^b^c` | Acorde: varios `^` en un paso suenan a la vez (hasta 4 notas; solo en pistas con instrumento) | `1^0^4^7` |
| `@g` | Volumen del paso (lineal, de 0 a 4) | `3@0.5` |
| `rN` | Retrigger / stutter: el paso se divide en N partes y el corte vuelve a empezar en cada una (de 1 a 16) | `3r4` |
| `~Hz` | Corte del primer filtro de la pista desde este golpe hasta el siguiente (parameter lock, de 20 a 20000 Hz); un golpe sin `~` vuelve al corte de `:fx` | `3~800` |
| `{efecto=valor,clave=valor}` | Un efecto solo en este golpe, con sus parámetros; varios, cada uno en sus llaves | `3{lp=800,q=4}{crush=6}` |
| `{dur=...,fit=...}` | La forma del corte solo en este golpe (manda sobre la de `cortes:set`): `dur` (ms, figura `1/8` o compases `2bars`), `fit` (`trim`, `stretch`, `loop`), `loop_start`, `loop_end`, `bend`, `bend_time`, `rev` (1 o 0), `formant`, `warp` (un número) y `smear`, en sus propias llaves (sin efectos) | `3{dur=1/8,fit=loop}{lp=800}`, `1{bend=-12,bend_time=200}` |
| `!` | Accent (solo en un sintetizador): la nota suena más fuerte (en el acid, también más abierta) | `1!`, en `melody` `c!` |
| `/` | Slide (solo en un sintetizador): la nota llega ligada desde la anterior, deslizándose hasta su altura sin volver a disparar las envolventes | `1^3/`, en `melody` `eb/` |
| `{sub=n,sub_div=n,...}` | El sub de esta nota (solo en un sintetizador): manda sobre el de su tabla mientras suena; claves `sub`, `sub_div`, `sub_wave`, `sub_pan` y `sub_drive`, en sus propias llaves (sin efectos) | `1{sub=0.8,sub_div=3}`, en `melody` `c{sub=0}` |

Los sufijos se combinan en cualquier orden, cada uno una vez (salvo `^`,
que repetido hace un acorde): `3'^7@0.5r2` es el corte 3, al revés, una quinta arriba, a media
intensidad y repetido dos veces.

**`^` o `%`.** `^` es el pitch de un sampler clásico: lee el corte más
deprisa o más despacio, así que al subir dura menos y al bajar, más (una
octava abajo, el doble). `%` transpone sin tocar la duración: la caja a
`%-12` suena una octava más grave y ocupa lo mismo que antes. Por dentro
lee el corte en granos de 30 ms que se solapan, cada uno a la velocidad
del pitch y alineado con el anterior para que no se cancelen; el primer
grano empieza en el golpe, así que el ataque queda en su sitio. Hasta ±12
semitonos va bien; más allá los golpes se emborronan y suena metálico (la
carga avisa en la línea de estado). Con `%0` suena exactamente igual que
sin nada. En un instrumento, `keep = true` hace lo mismo con todas sus
notas.

**Formantes.** Al transponer, con `^` o con `%`, la envolvente del sonido
(sus formantes: lo que hace que una vocal sea una «a» o el cuerpo de una
caja) se mueve con el tono: una voz subida suena a ardilla y una caja
bajada, de juguete. `pista:formant(0)` los deja donde estaban en los
pasos con `%`, y `pista:formant(n)` los desplaza `n` semitonos por su
cuenta, también en los pasos sin pitch (otro timbre, la misma nota y la
misma duración: el golpe pasa por los granos como un `%0`). Es la misma
regla que `formant` en un corte (`cortes:set(3, { formant = 4 })`) o en
un paso (`3{formant=4}`), que mandan sobre el de la pista. En un
instrumento va en su tabla: `sample:instrument({ keep = true, formant = 0
})`. Cada grano se analiza con LPC y se le cambia la envolvente; cuesta
otro 2 % de un núcleo por voz. Con `^` no actúa (el sampler clásico lo
mueve todo), y si no hay ningún paso en el que actúe, la carga avisa. Va
mejor en voz, bajo y sintes, entre -12 y 12 semitonos: en percusión o
ruido suena artificial, y más allá de una octava aparecen artefactos.

**Efectos por paso (`{...}`).** Cualquier efecto de `:fx`, solo en ese
golpe: `3{lp=800}` lo filtra, `3{crush=4,downsample=3}{drive=8}` lo
ensucia. Dentro de las llaves va el efecto (su nombre o un alias: `lp`,
`hp`, `crush`, `comp`, `drive`, `gain`, `eq`, `dyneq`, `filter`...), `=` y
el valor de su parámetro principal (el primer número de su tabla: `cutoff`,
`bits`, `threshold`, `drive`, `level`...) y, tras comas, los demás
`clave=valor` (`{filter,type=highpass,cutoff=300}`). Lo que no se da, por
defecto. Un valor puede ser una **rampa del golpe**: `3{lp=200>4000}` abre
el filtro durante el paso, `3{lp=200>4000:4}` durante 4 pasos, y luego se
queda arriba; con retrigger (`3r4{lp=200>4000}`) cada subdisparo sigue la
rampa por donde va. Dentro de las llaves puede haber espacios. El tracker
los enseña (`03{lp∿,crush}`; `∿`, lo que lleva rampa), el autocompletado
ofrece efectos y parámetros dentro de las llaves y el diagnóstico en vivo
subraya el paso con un efecto mal escrito.

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4{crush=4}{lp=900,q=6} .  5 6 2r4{lp=300>9000} .  7 . 8{hp=2000} .")
```

Cada golpe con efectos los lleva en su voz, con su propio estado: los
demás golpes suenan exactamente igual que sin ellos (y la cola del
efecto, como mucho 100 ms, sigue sonando con su golpe). **Orden y
precedencia**: la voz (volumen del paso, envolvente y pan del corte) →
efectos del paso y del corte → efectos de la pista → volumen, pan y mute
de la pista → mezcla (envíos, buses y limitador). Entre el paso y su
corte manda el paso: un efecto del mismo tipo que uno de `cortes:fx`
(el mismo filtro, otro bitcrusher...) lo sustituye en ese golpe, y los
demás van detrás de los del corte; entre los dos, como mucho 4 efectos (si
no caben, error con la línea del `steps`). Los efectos de la pista no se
pueden quitar para un golpe (suenan sobre la suma de todos): para mover su
filtro en un golpe está `~`, que manda sobre la automatización de la
pista. En un **instrumento** o una pista con **granos** no hay voces de
corte, así que un efecto de paso da error con la línea (usa los de la
pista).

**Redobles con rampa (`a..b`).** Un paso con `rN` se divide en N golpes (de 2 a 16), cada uno en su sitio
exacto del compás. Con `a..b` en sus llaves, cada golpe toma su parte del
camino de `a` (el primero) a `b` (el último), en línea recta:
`xr8{vol=0.3..1}` es un redoble que crece; `xr8{vol=1..0.2,pitch=0..+7}`
se apaga mientras sube una quinta.

- `vol=a..b` multiplica el volumen del paso (de 0 a 4).
- `pitch=a..b` suma semitonos a los del paso (el total, de -36 a 36). En
  un corte se lee más deprisa (también más corto); en un synth, la nota.
- En un bombo o un tom, las llaves de su golpe (`decay`, `sweep`,
  `sweep_t`, `tail`, `click`, `lp`); en la caja, el charles y las palmas,
  las suyas (`snap_decay`, `caida`, `decay`, `decay_abierto`, `metal`,
  `hp`...); en un FM, `lp`. Cuatro como mucho, más `vol` y `pitch`.

```lua
bpm(172)
local hh = hat{ preset = "metal" }
track("charles", hh)
  :steps("x x x x  x x x x  x x x x  xr16{vol=0.2..1,pitch=0..12,decay=10..60} . . .")
local sd = snare{ preset = "breakcore" }
track("caja", sd)
  :steps(". . . .  x . . .  . . . .  x . xr4{snap_decay=20..200} .")
```

Lo fijo de las mismas llaves queda debajo (`x{open}r4{decay_abierto=50..400}`
es un redoble abierto que se alarga). Todo se calcula al cargar; sin `a..b`,
un `rN` suena como siempre. Error con la línea si falta el `rN`, si el valor
se sale de su rango o si la clave no es de ese instrumento; `a..b` no vale
en los efectos por paso (para ellos, `{lp=200>4000}`, la rampa dentro del
golpe).

**`~` (corte por paso).** Necesita un filtro en la pista
(`:fx("lowpass", { cutoff = 3000 })`): `"1~300 . 2 .  1 . 2~8000 ."` cierra
el filtro en el primer golpe y lo abre del todo en la segunda caja. Mueve
siempre el primer filtro de la pista, aunque el corte tenga su propio
filtro con `cortes:fx`.

**Automatización.** Todos los números de la tabla de `:fx` (de la pista o
de un corte con `cortes:fx`), de `bus()` y de `:grains`, y el volumen, el
pan y los envíos de la pista (`:gain()`, `:pan()`, `:send()`), admiten
`ramp(desde, hasta, "4 compases")` (una rampa que se repite) o
`lfo(frecuencia, mín, máx)` (un seno) en lugar de un número. Lo que no
(tipos, `time` del delay, lo que se prepara al cargar...) da error con la
línea y el porqué: la tabla completa, «Qué se puede automatizar», está en
la sección 4, tras `lfo`. Las dos dependen solo de la posición de la
canción: son deterministas y recargar no las desplaza. Todo lo que se
mueve (curvas y `~`) se suaviza en unos 5 ms y el filtro recalcula sus
coeficientes cada 32 muestras: no hay clics. El panel de efectos marca los
parámetros que se mueven (`› LP 200 Hz q0.71 ∿cutoff`) y el tracker enseña
el `~` de cada paso.

**Con etiquetas**, los sufijos igual: `kick^7@0.5`, `snare'r2`. Un `r` y
un número pegados al final de la etiqueta son el retrigger (`kickr4` es
`kick` repetido 4 veces), por eso ninguna etiqueta puede acabar así.

Mientras escribes, el editor revisa cada `steps("...")` sin esperar a
guardar: el paso con error sale subrayado en rojo y el aviso (`⚠ línea N:
...`) aparece al pie del editor. Comprueba la notación, las etiquetas, que
haya tantos pasos como la longitud de la pista (16, o el número de
`:length(n)` escrito en la misma cadena de `track(...)` o en la que define
esa pista; si `n` no es un número escrito tal cual, no los cuenta) y los
rangos de volumen, pitch y retrigger; los cortes que no existen se ven al
cargar. Las etiquetas que conoce son las de lo último
cargado, las del proyecto y las que el texto pone con `:name()`, de
cualquier pista: si una etiqueta no es de esa pista, lo dice la carga.
Igual con `melody("...")`: subraya la nota que no se entiende (`h`, un
acorde de más de 4 notas, un `^`, un sufijo roto), los `_` sin nota antes,
los pasos de más o de menos y los rangos de volumen y retrigger; lo lejos
que queda una nota de la raíz (±36 semitonos) depende del instrumento, así
que lo dice la carga. Y en cada `:fx(...)` subraya un efecto que no
existe y, en `cortes:fx("...", ...)`, una etiqueta que no conoce nadie
(los números de corte que no existen los dice la carga).

Con etiquetas, el tracker muestra el nombre en vez del número (`kick^7`) y
la vista del sample pone cada etiqueta junto al número de su corte.

### Etiquetar cortes desde la interfaz

Sin tocar el script: en el modo tocar, toca el corte (queda seleccionado,
resaltado en la vista del sample) o elígelo con «Corte siguiente» / «Corte
anterior» de la paleta. Luego «Etiquetar el corte seleccionado» (F1) abre
la línea de órdenes con `etiquetar N ` escrito: pon el nombre y Enter. Si
los cortes ya están escritos en el código (`slice({ ... })`, por ejemplo
tras moverlos en la onda), la etiqueta va en su entrada (`{0, 110.5,
"kick"}`) y se guarda con Ctrl-S. Si no, se guarda en el proyecto abierto
(si no hay, con `guardar`), vale
para todas las pistas de ese sample cortado igual y se recarga al momento.
Si el script ya nombra ese corte con `:name()`, manda el script y el
mensaje lo avisa.

Ejemplos:

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
-- Básico, agrupado por tiempos.
track("a", amen):steps("1 . . 1  . . 3 .  1 . 5 .  . 3 . 6")
-- Con efectos por paso.
track("b", amen):steps("1 . 3' .  1^7 . 5@0.5 .  . 3r4 . 6  x . . 7'^-12@0.8")
```

> **Usado en el tutorial:** [paso 3, Cargar un break y trocearlo](PRIMERA-CANCION.md#paso-3-cargar-un-break-y-trocearlo).

### La nota de cada corte

Si el sample es una melodía (una voz, un riff, un bajo) y lo cortas, cada
corte dice qué nota toca, en cifrado americano con sostenidos y C4 = 60
(como en `melody`): la vista del sample la escribe junto al número de su
marca (`3 G#4`, o `3 voz G#4` con etiqueta), y «Notas de los cortes» (F1)
las lista con su desafinación si pasa de 10 cents (`1 C4 · 2 E4 · 3 —
· 4 A4 -30¢`). Un corte sin tono claro (una caja, un charles, ruido) no
tiene nota (`—`); un bombo con cola sí suele tenerla. Si un corte coge dos
notas, dice la que más suena: muévelo (`,` `.`) o pide más cortes. Mover
un corte vuelve a calcular su nota.

En Lua, `cortes:note(i)` devuelve el nombre (`"G#4"`) y los cents, o `nil`:
sirve tal cual en `melody` o como `root` de un instrumento, para que lo que
añadas encaje con el sample:

```lua
local voz = sample("amen.wav"):slice(8)
track("voz", voz):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
local raiz = voz:note(1) or "C2"
track("bajo", synth("sub", {})):melody(raiz .. " _ _ _  _ _ _ _  . . . .  . . . .")
```

> **Usado en el tutorial:** [paso 4, El primer patrón de batería](PRIMERA-CANCION.md#paso-4-el-primer-patrón-de-batería).

## 4. API de Lua

El script se ejecuta entero en cada carga. Cada llamada construye el modelo
de la canción; nada suena hasta que la carga termina bien (ver la sección
5). Solo están las librerías `math`, `string`, `table` y `utf8` (no `io` ni
`os`), y una carga tiene dos límites: un script que tarda más de 2 s o
que usa más de 256 MB de memoria se corta con su error (y la línea donde
iba, si se sabe), y sigue sonando lo anterior. Una canción normal usa
menos de 1 MB y tarda milisegundos; los dos se cambian en `[script]`
(`memoria`, en MB, y `tiempo`, en segundos; ver «Configuración»).

Para que esos límites no se puedan rodear:

- `pcall` y `xpcall` atrapan los errores de siempre, pero no el del límite
  de tiempo: pasado el límite, lo devuelven tal cual.
- `setmetatable` no admite `__gc` (un finalizador no tiene límite de
  tiempo).
- `string.find`, `match`, `gmatch` y `gsub` rechazan un patrón con dos o
  más cuantificadores (`*`, `+`, `-`, `?`) si, en el peor caso, podría
  tardar demasiado sobre una cadena tan larga («el patrón es demasiado
  costoso»). Con uno, nunca.
- Una función que aun así no vuelve se abandona un segundo después del
  límite («se abandona la carga»), y la interfaz sigue respondiendo.
- El texto de un patrón (`steps`, `melody`, `rotate`...) ocupa como mucho
  32 KiB: 64 pasos de 512 caracteres, de sobra.
- `dofile` y `loadfile` no existen (el script es un solo archivo).
  `print(...)` no escribe en la terminal: su línea sale en los avisos de
  la carga (en el mensaje del editor), como mucho las 20 primeras.

El resto de esta sección se genera a partir del registro de la API
(`script/src/api.rs`), el mismo que usa el autocompletado del editor. Para
cambiarla, edita el registro y ejecuta `cargo run -p script --example guia`.

<!-- api:inicio (generado desde script/src/api.rs) -->

### `bpm(n)`

Tempo en pulsos por minuto, de 20 a 400. Si no se llama, se mantiene el que haya (o el del proyecto).

- `n`: pulsos por minuto (20 a 400, admite decimales)

```lua
bpm(174)
```

### `sample(ruta [, opciones])`

Devuelve: sample.

Carga un WAV (y, con opciones, lo prepara: recorte, normalizado, fundidos). La ruta se busca, en orden: en la carpeta de samples del proyecto (`samples =` del `.sampler`) o, sin ella, junto al script; junto al script; en `samples/` junto al script; y en la carpeta global (`[samples] carpeta` de `config.toml`). Gana la primera; si otra tiene un archivo distinto con ese nombre, avisa. Si no está en ninguna, avisa con dónde se buscó y suena en silencio (el resto de la canción sigue). Recargar el script no vuelve a leer el archivo si no ha cambiado. Las opciones (tabla de abajo) preparan el sample al cargarlo, en este orden: recortar el silencio de los extremos, normalizar el pico y los fundidos; se guarda para la carga siguiente. Los cortes, los ajustes en ms y `stretch` van sobre el sample ya preparado (recortar desplaza los ms).

- `ruta`: archivo WAV, FLAC, MP3, OGG o AIFF (cualquier frecuencia; se resamplea al cargar)
- `opciones`: tabla con las de la tabla de abajo

| Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- |
| `trim` | recorta el silencio del principio y del final: `true` (por debajo de -60 dB) o el nivel en dB | `false` | `true`, `false` o -120–0 |
| `normalize` | lleva el pico a 0 dB (`true`) o al nivel en dB que se diga | `false` | `true`, `false` o -60–0 |
| `fade_in` | fundido de entrada, en ms | `0` | 0–10000 |
| `fade_out` | fundido de salida, en ms | `0` | 0–10000 |

```lua
local amen = sample("amen.wav")
-- Sin el silencio de los extremos, con el pico a -1 dB y sin chasquido al final.
local limpio = sample("amen.wav", { trim = true, normalize = -1, fade_out = 10 })
```

### `track(nombre, cortes) / track(nombre)`

Devuelve: pista.

Define una pista que toca esos cortes, o recupera una ya definida. Con dos argumentos define (o redefine) la pista; con uno, recupera una pista ya definida para seguir configurándola. Hay como mucho 8 pistas; suenan a la vez y se suman. Todos los métodos de la pista devuelven la pista, así que se pueden encadenar.

- `nombre`: nombre de la pista; conserva su pista del motor entre recargas
- `cortes`: lo que devuelve `sample(...):slice(n)` o `:slice_at(i)`

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
track("drums"):steps("1 . . .  3 . . .  1 . . .  3 . . .")
```

### `bpm_ramp(desde, hasta, duración)`

Rampa de tempo: de desde a hasta BPM en esos compases, y se queda en hasta. Manda sobre `bpm()`. Cada compás suena a su tempo (cuantizado al compás: el compás `k` desde que entra, a `desde + (hasta − desde)·k/n`), así que los pasos siguen cayendo al frame exacto; el delay desliza su tiempo para no hacer clic. Entra al empezar el compás, como todo cambio del script, y recargar el mismo script no la vuelve a empezar. Quitarla (con un `bpm()`) la para.

- `desde`: tempo del primer compás (20 a 400)
- `hasta`: tempo al acabar (20 a 400)
- `duración`: `"N compases"` (hasta 64)

```lua
-- De 140 a 174 en 16 compases.
bpm_ramp(140, 174, "16 compases")
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

### `meter(n, d)`

Compás n/d (3/4, 7/8...): cuántas semicorcheas tiene cada compás. Por defecto 4/4 (16 pasos). 3/4 son 12 pasos, 7/8 son 14, 5/4 son 20. Los cambios entran al empezar el compás. Las pistas siguen contando semicorcheas: una de 16 pasos en un 3/4 se desfasa; dale `:length(12)`. El metrónomo marca un pulso cada negra (cada corchea en x/8, cada semicorchea en x/16) con acento en el primero.

- `n`: pulsos del compás
- `d`: figura del pulso: 4, 8 o 16

```lua
meter(3, 4)
local amen = sample("amen.wav"):slice(8)
track("vals", amen):length(12):steps("1 . . .  2 . 3 .  2 . 3 .")
```

### `metronome([sí])`

Enciende (o, con false, apaga) el metrónomo: un clic en cada pulso. El primer pulso del compás lleva acento (más agudo y más fuerte). Es para tocar y escuchar: el render exportado no lo lleva salvo que se pida (`exportar ... metronomo`, o `--metronome` en la línea de comandos). También se enciende y apaga desde la paleta. Sin llamarlo, se queda como esté.

- `sí`: `true` (por defecto) lo enciende; `false` lo apaga

```lua
bpm(170)
metronome(true)
```

### `priority(pistas)`

Qué pista manda cuando dos chocan en frecuencia: la primera de la lista, la que más. Solo la usa el análisis de choques de frecuencia («Choques de frecuencia» en la paleta, `--analyze-masking`): en cada choque, la sugerencia de recorte va a la pista que cede. Una pista de la lista manda sobre las que van detrás y sobre las que no están; entre dos que no están, manda la que suena más fuerte en esa banda (y, si suenan igual, la que se definió antes). Sin llamarla, siempre manda la más fuerte. Un nombre que no es de ninguna pista da un aviso. No cambia cómo suena nada.

- `pistas`: lista de nombres, de la que más manda a la que menos

```lua
local amen = sample("amen.wav"):slice(8)
track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
priority({ "kick", "drums" })
```

### `section(nombre, función)`

Una sección con nombre (intro, drop, break...): lo que cambian las pistas mientras suena. La función se llama al acabar el script, sobre una copia de las pistas definidas fuera de las secciones: dentro, `track("drums")` cambia esa pista solo en esta sección (patrón, efectos, `mute`, `solo`, `every`...) y `track("nueva", cortes)` añade una que solo suena aquí. Entre todas las secciones caben 8 pistas. Lo que es de toda la canción (`bpm`, `bpm_ramp`, `meter`, `bus`, `metronome`) va fuera. Dentro de una sección todo cuenta desde su primer compás: las vueltas de `every`, `fill`, `chance`, `humanize` y `:length()`, y las curvas de `ramp` y `lfo`. Las secciones se encadenan con `arrange()`; sin él suena solo la primera, como una canción sin secciones.

- `nombre`: el de la sección (único)
- `función`: `function() ... end` con lo que cambia

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
section("intro", function()
  track("drums"):fx("lowpass", { cutoff = ramp(300, 8000, "4 compases") })
end)
section("drop", function() end)
arrange({ {"intro", 4}, {"drop", 8} })
```

### `arrange({ {sección, compases}, ... })`

La línea de tiempo: las secciones en orden, cada una con sus compases. El motor toca la canción entera: al empezar cada compás mira en qué sección está y, si cambia, pone sus patrones (siempre al empezar el compás y todo junto). Al acabar vuelve a empezar. Recargar el script conserva la sección y el compás por los que iba; si esa sección ya no está, vuelve al principio con un aviso. Desde el modo tocar y la paleta se puede saltar a una sección, repetir la actual y volver a la línea de tiempo. Exportar sigue la línea de tiempo entera (hasta 256 compases). Una misma sección puede salir varias veces.

- `línea`: lista de `{"sección", compases}` (de 1 a 256 compases cada una)

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
section("intro", function() track("drums"):steps("1 . . .  . . . .  1 . . .  . . . .") end)
section("drop", function() end)
section("break", function() track("drums"):mute() end)
arrange({ {"intro", 4}, {"drop", 8}, {"break", 2}, {"drop", 8} })
```

### `variant(nombre, letra, función)`

Variante A o B de una sección o de una pista, para alternarlas en vivo. Con `nombre` de una sección, la función cambia sus pistas como dentro de `section()` (sin argumentos: `track("drums"):mute()`); con el de una pista de fuera de las secciones, la recibe (`function(t) t:steps("...") end`) y el cambio vale en todas las secciones donde suene. La letra es `"A"` o `"B"`; la que no se define es lo que está escrito. Al cargar se preparan las dos versiones de la canción y suena la A (al recargar, la que sonaba). «Alternar variante A/B» en la paleta o `v` en el modo tocar pasa a la otra: entra entera al empezar el compás siguiente y, con secciones, sigue por la misma sección y el mismo compás. Exportar graba la que suena.

- `nombre`: una sección o una pista de fuera de las secciones
- `letra`: `"A"` o `"B"`
- `función`: lo que cambia (con una pista, la recibe)

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
-- B: otro patrón para la misma pista; v en el modo tocar alterna.
variant("drums", "B", function(t)
  t:steps("1 . . 1  . . 3 .  1 . 5 .  . 3 . 6")
end)
```

### `bus(nombre, parámetros)`

Parámetros de un bus de envío (delay o reverb), para toda la canción. Hay dos buses que comparten todas las pistas: un delay sincronizado al tempo y una reverb. Cada pista les manda una parte de su salida con `pista:send(nombre, nivel)` (después de su volumen, mute y solo) y lo que devuelven se suma al master antes del limitador. Sin `bus()`, los valores por defecto. Los cambios entran al empezar el compás, como el tempo; la cola del delay y de la reverb sigue sonando aunque se pare el secuenciador. Una clave desconocida da error.

- `nombre`: `"delay"` o `"reverb"`
- `parámetros`: tabla con los de la tabla de abajo (los que falten, por defecto)

| Bus | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"delay"` | `time` | tiempo entre repeticiones (negra, corchea con puntillo, corchea, semicorchea) | `"1/8"` | `"1/4"`, `"3/16"`, `"1/8"` o `"1/16"` |
|  | `feedback` | cuánto de cada repetición vuelve a entrar | `0.4` | 0–0.95 |
|  | `level` | volumen de lo que devuelve el bus | `0.8` | 0–1 |
| `"reverb"` | `size` | tamaño de la sala (cola más larga) | `0.7` | 0–1 |
|  | `damp` | cuánto se apagan los agudos de la cola | `0.5` | 0–1 |
|  | `level` | volumen de lo que devuelve el bus | `0.8` | 0–1 |

```lua
local amen = sample("amen.wav"):slice(8)
bus("delay", { time = "3/16", feedback = 0.5, level = 0.7 })
bus("reverb", { size = 0.8, damp = 0.4 })
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :send("reverb", 0.2)
-- Solo la caja, al delay.
track("caja", amen:slice_at(2))
  :steps(". . . .  x . . .  . . . .  x . . .")
  :send("delay", 0.6)
```

### `group(nombre, pistas)`

Devuelve: grupo.

Junta varias pistas: se suman y pasan juntas por los efectos, el volumen, el pan y los envíos del grupo. Cada pista del grupo manda su salida (después de su volumen, pan, mute y solo) al grupo en vez de al master; el grupo pasa la suma por su cadena (`grupo:fx`, como la de una pista) y la manda al master con su volumen y su pan. Así un compresor o una saturación reaccionan a todas a la vez, como en una mesa de mezclas. Los envíos de cada pista (`pista:send`) no pasan por el grupo; los del grupo (`grupo:send`) mandan la suma. Cada pista va a un grupo como mucho, y hay 4 grupos; un grupo no va a otro. Es de toda la canción (va fuera de `section()`) y entra al empezar el compás, como los buses. Para cambiar uno ya creado, `group(nombre)` sin la lista. Las pistas pueden definirse después; si alguna no existe, error.

- `nombre`: nombre del grupo
- `pistas`: lista de nombres de pista: `{ "kick", "snare" }` (sin ella, el grupo ya creado)

```lua
local amen = sample("amen.wav"):slice(8)
track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")
track("caja", amen:slice_at(3)):steps(". . . .  x . . .  . . . .  x . . .")
-- El compresor oye las dos a la vez y las pega.
group("bateria", { "kick", "caja" })
  :fx("compressor", { threshold = -20, ratio = 4, makeup = 3 })
  :gain(0.9)
  :send("reverb", 0.1)
```

### `grupo:fx(nombre, parámetros)`

Devuelve: grupo.

Añade un efecto a la cadena del grupo (sobre la suma de sus pistas). Los mismos efectos y parámetros que `pista:fx` (hasta 4, en orden), con `ramp()`, `lfo()` y `macro()` en los que se mueven. El `sidechain` del EQ dinámico puede ser cualquier pista, también una del grupo.

- `nombre`: efecto (los de `pista:fx`)
- `parámetros`: tabla con sus parámetros

### `grupo:gain(g)`

Devuelve: grupo.

Volumen del grupo (lineal, 0 a 4), después de sus efectos. Se suma al de cada pista. Admite `ramp()`, `lfo()` y `macro()`.

- `g`: volumen (1 = tal cual), `ramp()`, `lfo()` o `macro()`

### `grupo:pan(p)`

Devuelve: grupo.

Pan del grupo (-1 izquierda, 1 derecha), después de su volumen. Admite `ramp()`, `lfo()` y `macro()`.

- `p`: de -1 a 1, `ramp()`, `lfo()` o `macro()`

### `grupo:send(bus, nivel)`

Devuelve: grupo.

Manda la suma del grupo (tras su volumen y su pan) al delay o a la reverb. Aparte de los envíos de cada pista, que no pasan por el grupo. Admite `ramp()`, `lfo()` y `macro()`.

- `bus`: `"delay"` o `"reverb"`
- `nivel`: cuánto se manda (0 a 1)

### `arp(notas [, opciones])`

Arpegiador: convierte unas notas en un patrón de `melody`, al cargar y siempre igual. Devuelve un arpegio que `pista:melody()` toca como si lo hubieras escrito (también en `every`): vale en cualquier pista con notas (`sh101`, `sub`, `subharm`, `acid`, un instrumento de samples o una pista de cortes, donde C4 es el corte 1). `tostring()` da el texto que suena (`"c3 d#3 g3 c3 ..."`). Las notas llevan octava (`"c3 eb3 g3"`, `"c3+eb3+g3"`, o una tabla de nombres o números MIDI) y se tocan en el orden de `modo`, por `oct` octavas, una cada `div` (sobre la rejilla de semicorcheas), con su `gate` (o ligadas con `"legato"`), `swing` en las pares, `acento`, `silencios`, un sufijo por nota (`por_paso`) y `largo` pasos (por defecto, los de la pista). Se calcula al cargar, sin azar (salvo `modo = "azar"` con su `semilla`): la misma entrada da siempre lo mismo.

- `notas`: notas con octava: `"c3 eb3 g3"` (o con `+`), o una tabla de nombres o números MIDI (1 a 32 notas)
- `opciones`: tabla con el modo y el ritmo (ver abajo)

| Tabla | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"arp"` | `modo` | en qué orden suenan (ver la tabla de modos) | `"sube"` | `"sube"`, `"baja"`, `"sube_baja"`, `"sube_baja_sin"`, `"baja_sube"`, `"baja_sube_sin"`, `"orden"`, `"converge"`, `"diverge"` o `"azar"` |
|  | `oct` | octavas que recorre (las notas, y luego una, dos o tres octavas más arriba) | `1` | 1–4 |
|  | `oct_modo` | cómo se reparten las octavas: el ciclo entero en cada octava (`ciclo`: c3 e3 g3 c4 e4 g4) o cada nota en todas antes de la siguiente (`nota`: c3 c4 e3 e4 g3 g4) | `"ciclo"` | `"ciclo"` o `"nota"` |
|  | `div` | lo que dura cada nota: una figura que caiga en la rejilla de semicorcheas (`"1/16"`, `"1/8"`, `"3/16"`, `"1/4"`; sin tresillos), compases (`"1 compás"`) o pasos (un número) | `"1/16"` | figura, compases o 1–64 |
|  | `gate` | la parte de sus pasos que suena cada nota, redondeada a pasos enteros (como poco uno); `"legato"`: hasta la siguiente y ligada con `/` (el glide de un sh101 en `auto`) | `1` | `"legato"` o 0.05–1 |
|  | `swing` | swing de las notas pares (la 2.ª, la 4.ª...), en porcentaje como `pista:swing`: 50 recto, 66 casi tresillo | `50` | 50–75 |
|  | `acento` | qué notas llevan acento (`!`), por su posición, y se repite: `"x . . x"` | `ninguno` | posiciones `x` o `.` |
|  | `acento_vol` | con él, el acento es de volumen: las notas sin acento suenan a este volumen (`@`), también en cortes e instrumentos de samples | `ninguno` | 0–1 |
|  | `silencios` | qué notas suenan (`x`) y cuáles son un silencio (`.`), por su posición, y se repite; el silencio gasta su nota | `ninguno` | posiciones `x` o `.` |
|  | `por_paso` | un sufijo de paso para cada nota, por su posición, y se repite: `{ "", "@0.5" }` (los de `melody`: `@`, `r2`, `{sub=0.8}`...) | `ninguno` | texto o tabla de textos |
|  | `largo` | pasos del patrón que devuelve (o `"2 compases"`): se repite o se corta ahí; por defecto, los de la pista | `los de la pista` | 1–64 |
|  | `inicio` | notas del arpegio que se saltan al empezar (desfase) | `0` | 0–255 |
|  | `unicas` | quita las notas repetidas de la entrada (se queda la primera) | `false` | `true` o `false` |
|  | `semilla` | semilla de `modo = "azar"` (obligatoria con él): la misma, el mismo arpegio | `ninguna` | entero de 0 en adelante |


| Modo | Qué hace |
| --- | --- |
| `"sube"` | de grave a agudo: c e g |
| `"baja"` | de agudo a grave: g e c |
| `"sube_baja"` | sube y baja repitiendo los extremos: c e g g e c |
| `"sube_baja_sin"` | sube y baja sin repetirlos: c e g e |
| `"baja_sube"` | baja y sube repitiendo los extremos: g e c c e g |
| `"baja_sube_sin"` | baja y sube sin repetirlos: g e c e |
| `"orden"` | en el orden escrito (sin ordenar) |
| `"converge"` | de los extremos al centro: c g e (con cuatro notas, c b e g) |
| `"diverge"` | del centro a los extremos (`converge` al revés): e g c |
| `"azar"` | cada ciclo, las mismas notas en otro orden; solo con `semilla` |
```lua
bpm(124)
track("bajo", sh101{ cutoff = 900, glide = 40, glide_mode = "auto" })
  :melody(arp("c3 eb3 g3", { modo = "sube", oct = 2, div = "1/16" }))
```

### `euclid(k, n [, golpe [, pasos]])`

Patrón euclídeo: k golpes repartidos por igual en n pasos, repetido hasta llenar el patrón. Devuelve texto en mini-notación para `steps`. Empieza por un golpe (el paso `i` suena si `i·k mod n < k`); para desplazarlo, `rotate`. El ritmo se repite hasta llenar `pasos` (16 por defecto; para una pista con `:length(n)`, pasa su longitud) y se corta ahí si `n` no lo divide. El golpe puede ser cualquier paso que suene, con sufijos o una etiqueta.

- `k`: golpes (0 a n)
- `n`: pasos del ritmo (1 a 64)
- `golpe`: el paso que suena (por defecto "x", el corte 1)
- `pasos`: longitud del patrón que devuelve (1 a 64; por defecto 16)

```lua
local amen = sample("amen.wav"):slice(8)
-- "1 . . 1  . . 1 .  1 . . 1  . . 1 ."
track("kick", amen):steps(euclid(3, 8, "1"))
track("hats", amen):steps(euclid(5, 16, "2@0.6"))
-- Tres golpes en 12 pasos, contra el compás de 16.
track("tres", amen):length(12):steps(euclid(3, 12, "3", 12))
```

### `rotate(patrón, n)`

Desplaza un patrón n pasos: positivo, más tarde; negativo, antes. Los pasos que se salen por un lado entran por el otro. Devuelve texto en mini-notación; se puede combinar con las demás funciones de patrones.

- `patrón`: patrón en mini-notación (de 1 a 64 pasos)
- `n`: pasos que se desplaza (negativo: hacia antes)

```lua
local amen = sample("amen.wav"):slice(8)
-- El break empezando en su segundo tiempo.
track("drums", amen):steps(rotate("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .", -4))
-- Un euclídeo que empieza más tarde.
track("kick", amen):steps(rotate(euclid(3, 8, "1"), 2))
```

### `reverse_pattern(patrón)`

El patrón al revés: el último paso pasa a ser el primero. Invierte el orden de los pasos, no el sonido de cada golpe: para que un golpe suene al revés está el sufijo `'` (y `c:reverse()` en `every`).

- `patrón`: patrón en mini-notación (de 1 a 64 pasos)

```lua
local amen = sample("amen.wav"):slice(8)
local base = "1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."
track("drums", amen)
  :steps(base)
  :every(4, function(c) c:steps(reverse_pattern(base)) end)
```

### `mutate(patrón, p [, semilla])`

Cambia cada paso, con probabilidad p, por otro del mismo patrón al azar. Se queda con los golpes y silencios del patrón, solo los cambia de sitio aquí y allá. Con `semilla`, el resultado es siempre el mismo. Sin ella, el azar sigue la regla de `chance`: se tira al cargar (otro en cada carga, salvo con la semilla fija de los tests), y dentro de `every` cada compás sale distinto y el ciclo se repite.

- `patrón`: patrón en mini-notación (de 1 a 64 pasos)
- `p`: probabilidad de cambiar cada paso (0 a 1)
- `semilla`: número entero; con la misma, el mismo resultado

```lua
local amen = sample("amen.wav"):slice(8)
local base = "1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."
-- Una variación fija (semilla 7) y, cada 2 compases, otra nueva.
track("drums", amen)
  :steps(mutate(base, 0.25, 7))
  :every(2, function(c) c:steps(mutate(base, 0.3)) end)
```

### `shuffle(patrón [, semilla])`

Los mismos pasos en otro orden al azar. Conserva cada golpe y cada silencio, solo los cambia de sitio. La semilla funciona como en `mutate`: con ella, siempre el mismo orden; sin ella, el azar de la carga (como `chance`).

- `patrón`: patrón en mini-notación (de 1 a 64 pasos)
- `semilla`: número entero; con la misma, el mismo orden

```lua
local amen = sample("amen.wav"):slice(8)
-- Los golpes del break en un orden nuevo, siempre el mismo (semilla 3).
track("drums", amen):steps(shuffle("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .", 3))
```

### `ramp(desde, hasta, duración)`

Valor que va de desde a hasta en esa duración y vuelve a empezar (en lugar de un número). Se pone en lugar de un número: en la tabla de `:fx`, de `bus()` o de `:grains`, o en `:gain()`, `:pan()` y `:send()` (lo que lo admite y lo que no, con el porqué, en la tabla de «Qué se puede automatizar», justo después de `lfo`). Es una rampa en diente de sierra alineada con la canción: con `"4 compases"` sube en los compases 0-3, otra vez en los 4-7... (como `every`, cuenta desde que arranca el secuenciador, así que recargar no la desplaza). Las frecuencias suben en escala logarítmica (de 200 a 4000 Hz, la mitad del camino es 894 Hz). Entra con el patrón al empezar el compás y se suaviza: nunca hace clic. También vale en la tabla de `:grains` y `:freeze` (y en el `pos` de `freeze`): ahí se mira al nacer cada grano (`size` y `density`, en escala logarítmica).

- `desde`: valor al empezar
- `hasta`: valor al acabar
- `duración`: `"N compases"` o `"N pasos"` (hasta 64 compases)

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  -- El filtro se abre durante 4 compases y vuelve a cerrarse.
  :fx("lowpass", { cutoff = ramp(200, 8000, "4 compases") })
```

### `lane(puntos [, opciones])`

Una lane de automatización suelta: se pone donde va un `ramp()` (en `:fx`, `:gain()`, `bus()`, `cortes:set`...). Los mismos puntos y opciones que `pista:auto()`, pero sin parámetro: sirve en cualquier sitio que admita curvas, también en un grupo o en los efectos de un corte. Con `mode = "once"`, fuera de la lane vale `rest` (por defecto, su primer punto). Ocupa un hueco de la tabla de lanes (hay 32).

- `puntos`: `{ {posición, valor [, curva]}, ... }` (posición en compases)
- `opciones`: `len`, `mode`, `offset`, `range`, `scale` y `rest`

### `master()`

Devuelve: master.

El master, para ponerle visualizaciones: `master():spectrum()`. Tiene `scope`, `spectrum`, `pitchwheel` y `spiral` (las de audio: las de rejilla son de una pista) y `viz_off`.

### `viz_off()`

Quita todas las visualizaciones (las de las pistas y las del master). Las que se pidan después, en el mismo script, sí salen.

### `lfo(frecuencia, mín, máx)`

Valor que oscila (seno) entre mín y máx (en lugar de un número). Como `ramp`, va en lugar de un número (ver la tabla que sigue). La frecuencia es un número en Hz (de 0.01 a 50) o lo que dura un ciclo en el tempo de la canción (`"1 compás"`, `"8 pasos"`). Empieza en `mín` cuando arranca el secuenciador; las frecuencias oscilan en escala logarítmica.

- `frecuencia`: Hz, o la duración de un ciclo: `"1 compás"`, `"8 pasos"`
- `mín`: valor más bajo
- `máx`: valor más alto

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("lowpass", { cutoff = lfo("2 compases", 400, 6000), q = 2 })
  :fx("distortion", { drive = 6, mix = lfo(0.5, 0, 0.8) })
```

#### Qué se puede automatizar

*Continuo*: la curva se evalúa cada 32 frames y se suaviza (~5 ms), también dentro de un golpe. *Por golpe*: cada golpe toma el valor de la curva al sonar y lo mantiene. *Por grano*: al nacer cada grano. Una curva en un parámetro que no la admite da error con la línea.

| Dónde | Admiten curva |
| --- | --- |
| `pista` | `gain` (continuo), `pan` (continuo), `send` (continuo), `pitch` (por golpe), `formant` (por golpe) |
| `fx("filter")` | `cutoff` (continuo), `q` (continuo) |
| `fx("bitcrush")` | `bits` (continuo), `downsample` (continuo) |
| `fx("compressor")` | `threshold` (continuo), `ratio` (continuo), `attack` (continuo), `release` (continuo), `makeup` (continuo) |
| `fx("distortion")` | `drive` (continuo), `mix` (continuo) |
| `fx("gain")` | `level` (continuo) |
| `fx("eq")` | `freq1` (continuo), `gain1` (continuo), `q1` (continuo), `freq2` (continuo), `gain2` (continuo), `q2` (continuo), `freq3` (continuo), `gain3` (continuo), `q3` (continuo), `freq4` (continuo), `gain4` (continuo), `q4` (continuo) |
| `fx("dyneq")` | `freq` (continuo), `q` (continuo), `threshold` (continuo), `ratio` (continuo), `range` (continuo), `attack` (continuo), `release` (continuo) |
| `fx("duck")` | `depth` (continuo), `attack` (continuo), `release` (continuo), `threshold` (continuo), `ratio` (continuo), `knee` (continuo) |
| `fx("flanger")` | `mix` (continuo), `rate` (continuo), `depth` (continuo), `delay` (continuo), `feedback` (continuo), `phase` (continuo) |
| `fx("phaser")` | `mix` (continuo), `rate` (continuo), `depth` (continuo), `center` (continuo), `feedback` (continuo), `phase` (continuo) |
| `fx("chorus")` | `mix` (continuo), `rate` (continuo), `depth` (continuo), `delay` (continuo), `phase` (continuo) |
| `bus("delay")` | `feedback` (continuo), `level` (continuo) |
| `bus("reverb")` | `size` (continuo), `damp` (continuo), `level` (continuo) |
| `cortes:set` | `attack` (por golpe), `release` (por golpe), `pan` (por golpe), `length` (por golpe), `crossfade` (por golpe), `bend` (por golpe), `bend_time` (por golpe), `formant` (por golpe) |
| `:grains` | `size` (por grano), `density` (por grano), `pos` (por grano), `speed` (por grano), `jitter` (por grano), `pitch` (por grano), `spread` (por grano) |
| `synth("acid")` | `cutoff` (continuo), `res` (continuo), `envmod` (continuo), `decay` (continuo), `accent` (continuo), `dist` (continuo), `glide` (continuo), `sub` (continuo), `sub_pan` (continuo), `sub_drive` (continuo) |
| `synth("sub")` | `tone` (continuo), `drive` (continuo), `glide` (continuo), `sub` (continuo), `sub_pan` (continuo), `sub_drive` (continuo) |
| `synth("subharm")` | `cutoff` (continuo), `res` (continuo), `envmod` (continuo), `fdecay` (continuo), `glide` (continuo), `drive` (continuo), `attack` (continuo), `decay` (continuo) |
| `synth("sh101")` | `saw` (continuo), `pulse` (continuo), `pw` (continuo), `pwm_amt` (continuo), `noise` (continuo), `cutoff` (continuo), `res` (continuo), `env_amt` (continuo), `kbd` (continuo), `res_comp` (continuo), `glide` (continuo), `lfo_rate` (continuo), `lfo_pitch` (continuo), `lfo_filter` (continuo), `drift` (continuo), `sub` (continuo), `sub_pan` (continuo), `sub_drive` (continuo) |
| `synth("kick")` | `sweep` (continuo), `sweep_t` (por golpe), `sweep_curve` (por golpe), `decay` (continuo), `tail` (por golpe), `click` (continuo), `click_t` (por golpe), `click_tone` (continuo), `body` (continuo), `drive` (continuo), `cutoff` (continuo), `level` (continuo), `pan` (continuo), `glide` (continuo) |
| `synth("fm")` | `level` (continuo), `pan` (continuo), `fb` (continuo), `cutoff` (continuo), `glide` (continuo), `vib_hz` (continuo), `vib_prof` (continuo), `fino1` (continuo), `nivel1` (continuo), `fino2` (continuo), `nivel2` (continuo), `fino3` (continuo), `nivel3` (continuo), `fino4` (continuo), `nivel4` (continuo) |
| `synth("snare")` | `caida` (continuo), `caida_t` (por golpe), `cuerpo` (continuo), `cuerpo_decay` (continuo), `ratio` (continuo), `cuerpo2` (continuo), `snap` (continuo), `snap_decay` (continuo), `snap_filtro` (continuo), `snap_q` (continuo), `ruido` (continuo), `tono_ruido` (continuo), `drive` (continuo), `cutoff` (continuo), `level` (continuo), `pan` (continuo), `glide` (continuo) |
| `synth("hat")` | `metal` (continuo), `hp` (continuo), `bp` (continuo), `q` (continuo), `brillo` (continuo), `decay` (continuo), `decay_abierto` (continuo), `ataque` (continuo), `curva` (continuo), `drive` (continuo), `cutoff` (continuo), `level` (continuo), `pan` (continuo), `glide` (continuo) |
| `synth("clap")` | `rafagas` (por golpe), `separacion` (por golpe), `decay` (continuo), `bp` (continuo), `q` (continuo), `drive` (continuo), `cutoff` (continuo), `level` (continuo), `pan` (continuo), `glide` (continuo) |
| `synth("tom")` | `sweep` (continuo), `sweep_t` (por golpe), `sweep_curve` (por golpe), `decay` (continuo), `tail` (por golpe), `click` (continuo), `click_t` (por golpe), `click_tone` (continuo), `body` (continuo), `drive` (continuo), `cutoff` (continuo), `level` (continuo), `pan` (continuo), `glide` (continuo) |
| `mod (todos)` | `amount` (continuo) |
| `mod {"ahdsr"}` | `a` (continuo), `h` (continuo), `d` (continuo), `s` (continuo), `r` (continuo) |
| `mod {"lfo"}` | `rate` (continuo) |
| `mod {"value"}` | `value` (continuo) |

| Dónde | No admiten curva | Por qué |
| --- | --- | --- |
| `pista` | `swing` | se convierte al cargar en el retraso de cada contratiempo (como `humanize`): es parte del patrón |
| `fx("filter")` | `type` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `fx("eq")` | `type1`, `type2`, `type3`, `type4` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `fx("dyneq")` | `type` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `fx("dyneq")` | `sidechain` | es una pista, no un número |
| `fx("duck")` | `source` | es una pista, no un número |
| `fx("duck")` | `mode`, `curve`, `tap` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `fx("duck")` | `filter`, `band` | es un filtro que se calcula al cargar y entra con el patrón al compás |
| `fx("flanger")` | `sync` | es una figura o compases ("1/4", "2 compases"), no un número que se recorra; para mover la velocidad, `rate` sin `sync` |
| `fx("flanger")` | `wave`, `invert` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `fx("phaser")` | `sync` | es una figura o compases ("1/4", "2 compases"), no un número que se recorra; para mover la velocidad, `rate` sin `sync` |
| `fx("phaser")` | `stages` | es un número de filtros: entre 4 y 6 etapas no hay nada que recorrer |
| `fx("phaser")` | `wave` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `fx("chorus")` | `sync` | es una figura o compases ("1/4", "2 compases"), no un número que se recorra; para mover la velocidad, `rate` sin `sync` |
| `fx("chorus")` | `voices` | cambia cuántas voces suenan, no cómo suenan: entra con el patrón al compás |
| `fx("chorus")` | `wave` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `bus("delay")` | `time` | es una figura ("1/8"), no un número; además, mover el retardo de una línea con repeticiones dentro suena a cambio de pitch |
| `slice` | `zero_cross` | se aplica al cargar, en el hilo de control (el sample o el bucle se preparan una vez): no suena en el tiempo |
| `cortes:set` | `play`, `fit`, `rev` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `cortes:set` | `dur` | es una duración que puede ser una figura ("1/8") o compases, no solo ms; para cambiarla golpe a golpe, en las llaves del paso (`3{dur=1/16}`) |
| `cortes:set` | `loop_start`, `loop_end` | son los puntos del tramo que se repite y cada golpe los lee al nacer; para cambiarlos golpe a golpe, en las llaves del paso (`3{loop_start=40}`) |
| `cortes:set` | `warp`, `smear` | se aplica al cargar, en el hilo de control (el sample o el bucle se preparan una vez): no suena en el tiempo |
| `:grains` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `instrument` | `root`, `adsr`, `formant` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `instrument` | `loop`, `crossfade` | se aplica al cargar, en el hilo de control (el sample o el bucle se preparan una vez): no suena en el tiempo |
| `instrument` | `voices` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `instrument` | `keep` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("acid")` | `wave`, `sub_wave` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("acid")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("acid")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("acid")` | `sub_div` | es un divisor entero: entre dividir por 2 y por 3 no hay nada que recorrer |
| `synth("sub")` | `wave`, `sub_wave` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("sub")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("sub")` | `attack`, `release` | la envolvente se fija con el sintetizador al cargar; para mover el volumen en el tiempo, el de la pista (`:gain()` con `ramp()` o `lfo()`) |
| `synth("sub")` | `sub_div` | es un divisor entero: entre dividir por 2 y por 3 no hay nada que recorrer |
| `synth("subharm")` | `o1`, `o2`, `s1`, `s2`, `s3`, `s4` | es una capa del subharm: sus divisores son enteros y su nivel y su pan entran con el patrón al compás |
| `synth("subharm")` | `wave` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("subharm")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("subharm")` | `voices` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("subharm")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("sh101")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("sh101")` | `pwm_src`, `vca`, `glide_mode`, `lfo_wave`, `sub_wave` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("sh101")` | `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("sh101")` | `hpf`, `lfo_sync`, `sub_div` | es un divisor entero: entre dividir por 2 y por 3 no hay nada que recorrer |
| `synth("sh101")` | `a`, `d`, `s`, `r` | la envolvente se fija con el sintetizador al cargar; para mover el volumen en el tiempo, el de la pista (`:gain()` con `ramp()` o `lfo()`) |
| `synth("sh101")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("kick")` | `preset` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("kick")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("kick")` | `phase` | es dónde empieza la onda de cada golpe y se fija con el bombo al cargar; para un golpe distinto, otro `kick{...}` en otra sección |
| `synth("kick")` | `choke` | es el fundido del golpe que se corta y se fija con el bombo al cargar: no suena en el tiempo |
| `synth("kick")` | `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("kick")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("fm")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("fm")` | `preset` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("fm")` | `algoritmo`, `voices`, `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("fm")` | `ops`, `vib_ret`, `ratio1`, `fijo1`, `vel1`, `tecla1`, `ratio2`, `fijo2`, `vel2`, `tecla2`, `ratio3`, `fijo3`, `vel3`, `tecla3`, `ratio4`, `fijo4`, `vel4`, `tecla4` | es del sonido del operador y se fija con el sintetizador al cargar; lo que se mueve en el tiempo es su nivel (`nivelN`) y su fino (`finoN`) |
| `synth("fm")` | `a1`, `d1`, `s1`, `r1`, `a2`, `d2`, `s2`, `r2`, `a3`, `d3`, `s3`, `r3`, `a4`, `d4`, `s4`, `r4` | la envolvente se fija con el sintetizador al cargar; para mover el volumen en el tiempo, el de la pista (`:gain()` con `ramp()` o `lfo()`) |
| `synth("fm")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("snare")` | `preset`, `snap_tipo` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("snare")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("snare")` | `choke` | es el fundido del golpe que se corta y se fija con el instrumento al cargar: no suena en el tiempo |
| `synth("snare")` | `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("snare")` | `variacion` | se fija con el instrumento al cargar: la secuencia de cada golpe sale de la semilla y del número del golpe, no del tiempo |
| `synth("snare")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("hat")` | `preset`, `fuente` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("hat")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("hat")` | `choke` | es el fundido del golpe que se corta y se fija con el instrumento al cargar: no suena en el tiempo |
| `synth("hat")` | `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("hat")` | `variacion` | se fija con el instrumento al cargar: la secuencia de cada golpe sale de la semilla y del número del golpe, no del tiempo |
| `synth("hat")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("clap")` | `preset` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("clap")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("clap")` | `choke` | es el fundido del golpe que se corta y se fija con el instrumento al cargar: no suena en el tiempo |
| `synth("clap")` | `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("clap")` | `variacion` | se fija con el instrumento al cargar: la secuencia de cada golpe sale de la semilla y del número del golpe, no del tiempo |
| `synth("clap")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `synth("tom")` | `preset` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `synth("tom")` | `root` | cada nota lo lee al nacer y el instrumento se valida entero al cargar; para cambiar la nota, la del paso (`^`) |
| `synth("tom")` | `phase` | es dónde empieza la onda de cada golpe y se fija con el bombo al cargar; para un golpe distinto, otro `kick{...}` en otra sección |
| `synth("tom")` | `choke` | es el fundido del golpe que se corta y se fija con el bombo al cargar: no suena en el tiempo |
| `synth("tom")` | `quality` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `synth("tom")` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `sample` | `trim`, `normalize`, `fade_in`, `fade_out` | se aplica al cargar, en el hilo de control (el sample o el bucle se preparan una vez): no suena en el tiempo |
| `mod (todos)` | `op`, `bipolar`, `bypass` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `mod {"ahdsr"}` | `curve_a`, `curve_d`, `curve_r` | es la forma de un tramo o una opción del dispositivo: se lee al nacer cada golpe |
| `mod {"env"}` | `points` | es una lista de valores o de puntos: entra con el set al compás |
| `mod {"env"}` | `len`, `sustain` | es la forma de un tramo o una opción del dispositivo: se lee al nacer cada golpe |
| `mod {"env"}` | `loop` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `mod {"lfo"}` | `wave`, `free` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `mod {"lfo"}` | `sync`, `phase`, `delay` | es la forma de un tramo o una opción del dispositivo: se lee al nacer cada golpe |
| `mod {"stepper"}` | `values` | es una lista de valores o de puntos: entra con el set al compás |
| `mod {"stepper"}` | `step`, `reset` | cambia cuántas cosas suenan, no cómo suenan: entra con el patrón al compás |
| `mod {"stepper"}` | `random` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `mod {"stepper"}` | `seed` | es la semilla del azar: entre dos semillas no hay nada continuo |
| `mod {"fader"}` | `from`, `to`, `time`, `delay` | es la forma de un tramo o una opción del dispositivo: se lee al nacer cada golpe |
| `mod {"fader"}` | `scale` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `mod {"velocity"}` | `min`, `max` | es la forma de un tramo o una opción del dispositivo: se lee al nacer cada golpe |
| `mod {"velocity"}` | `clamp` | elige entre valores con nombre (o sí/no): no hay nada entre uno y otro que recorrer |
| `mod {"keytrack"}` | `min`, `max`, `low`, `high` | es la forma de un tramo o una opción del dispositivo: se lee al nacer cada golpe |

### `mod(nombre, cadenas)`

Un conjunto de modulación por golpe (mod set): cada golpe o nota que lo usa arranca desde cero sus envolventes, sus LFO y sus pasos, con su propio estado. La modulación de `ramp`, `lfo`, las macros y las lanes sigue el reloj de la canción; esta sigue el golpe: empieza cuando suena y su release, con el note-off (el final del paso y sus `_`, o su `dur`; en un sintetizador, el de la nota, o la tecla MIDI al soltarla; sin note-off, un pad, se queda en su sustain hasta que acaba el corte). La tabla lleva una cadena por dominio (`vol`, `pan`, `pitch`, `cutoff`; ver abajo) y `range`. Una cadena es una lista de dispositivos (ver abajo) en orden, con `input`, el valor del que parte; cada dispositivo da un valor que su `op` combina con lo acumulado (por defecto, multiplica en `vol` y `cutoff` y suma en `pan` y `pitch`). Un dispositivo es una tabla con su tipo primero: `{ "ahdsr", a = 2, d = 180 }`; una cadena de un solo dispositivo puede ir sin la lista. Se asigna con `pista:mod`, `cortes:mod` o en un paso (`3{mod=nombre}`), que manda sobre el del corte y este sobre el de la pista; vale en cortes y sintetizadores. Va por golpe: varios golpes que suenan a la vez llevan cada uno el suyo; el cursor de un stepper es del set. Hasta 16 sets por canción, 8 dispositivos por cadena, 4 envolventes de puntos, 4 steppers y 256 valores de stepper por set. Entran al compás; un golpe que ya suena sigue con el set con el que nació. Se evalúa cada 32 frames desde el golpe y en línea recta entre medias. `pitch` no se mueve en los pasos con `%` ni con `bend`.

- `nombre`: su nombre (el de `3{mod=nombre}`), único en la canción
- `cadenas`: tabla con una cadena por dominio y `range` (ver abajo)

| Clave | Qué es | Por defecto | Valores |
| --- | --- | --- | --- |
| `vol` | volumen del golpe: multiplica el suyo (1, igual; 0, silencio) | `1` | 0–4 |
| `pan` | pan del golpe: se suma al suyo (-1 izquierda, 1 derecha) | `0` | -1–1 |
| `pitch` | altura: el valor por `range` semitonos, sumado a la nota | `0` | -1–1 |
| `cutoff` | corte del filtro paso bajo del golpe: de 0 (20 Hz) a 1 (20 kHz) en escala logarítmica; `input` también en Hz (más de 1); en un sintetizador, 1 es su propio corte y cada 0.1 menos, una octava abajo | `1` | 0–1 |
| `range` | semitonos del pitch con su valor en 1 | `12` | 0–48 |
| `op` | cómo combina su valor con lo acumulado | `"mul"` en vol y cutoff, `"add"` en pan y pitch | `"add"`, `"sub"`, `"mul"` o `"div"` |
| `amount` | lo que se escala su valor (en el LFO, su amplitud) | `1` | -64–64 |
| `bipolar` | lo que da de 0 a 1 pasa a ir de -1 a 1 (el LFO es bipolar por defecto) | `false` | `true` o `false` |
| `bypass` | apagado: la cadena sigue como si no estuviera | `false` | `true` o `false` |

Las cuatro últimas las llevan todos los dispositivos:

| Dispositivo | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"ahdsr"` | `a` | ataque, en ms | `5` | 0–60000 |
|  | `h` | retención arriba, en ms | `0` | 0–60000 |
|  | `d` | decaimiento hasta el sustain, en ms | `200` | 0–60000 |
|  | `s` | sustain: el nivel hasta el note-off | `0.5` | 0–1 |
|  | `r` | release tras el note-off, en ms | `150` | 0–60000 |
|  | `curve_a` | forma del ataque: 0 recta, positivo deprisa al principio, negativo despacio | `0` | -1–1 |
|  | `curve_d` | forma del decaimiento | `0.5` | -1–1 |
|  | `curve_r` | forma del release | `0.5` | -1–1 |
| `"env"` | `points` | los puntos: `{ {0, 0}, {0.1, 1, "exp"}, {1, 0} }` (curvas `linear`, `exp`, `smooth`, `step`) | obligatorio | de 1 a 64 puntos, posiciones de 0 a 1 en orden |
|  | `len` | lo que dura, en ms o una figura (`"1/4"`, `"2 compases"`, `"8 pasos"`, al tempo que suena) | `500` | más de 0, hasta 60000 ms o 64 compases |
|  | `loop` | qué hace al acabar: quedarse, repetirse adelante, atrás o ida y vuelta | `"off"` | `"off"`, `"forward"`, `"backward"` o `"pingpong"` |
|  | `sustain` | punto (desde 1) en el que se queda hasta el note-off; luego sigue hasta el final (sin bucle) | `ninguno` | un punto de la lista |
| `"lfo"` | `wave` | forma | `"sine"` | `"sine"`, `"tri"`, `"saw"`, `"square"` o `"random"` |
|  | `rate` | velocidad, en Hz (sin `sync`) | `4` | 0.01–50 |
|  | `sync` | atado al compás: lo que dura un ciclo (`"1/8"`, `"1 compás"`, `"3 pasos"`) o un número n, n ciclos por compás | libre, a `rate` | de 1/64 de compás a 64 compases |
|  | `phase` | fase al empezar, en grados | `0` | 0–360 |
|  | `delay` | ms quieto (en 0) antes de empezar | `0` | 0–60000 |
|  | `free` | la fase sigue la canción y no vuelve a empezar con el golpe | `false` | `true` o `false` |
| `"stepper"` | `values` | los valores (de 1 a 256) | obligatorio | una lista de números |
|  | `step` | pasos que avanza el cursor con cada golpe | `1` | entero de 0 a 16 |
|  | `random` | el cursor salta al azar (el mismo orden en cada render, de `seed`) | `false` | `true` o `false` |
|  | `seed` | semilla del azar | `1` | entero |
|  | `reset` | vuelve al primer valor cada n compases (0, nunca) | `0` | entero de 0 a 64 |
| `"fader"` | `from` | valor al empezar | `1` | -64–64 |
|  | `to` | valor al acabar | `0` | -64–64 |
|  | `time` | lo que tarda, en ms | `500` | 0–60000 |
|  | `delay` | ms antes de empezar | `0` | 0–60000 |
|  | `scale` | cómo va | `"linear"` | `"linear"`, `"exp"` (despacio al principio) o `"log"` (deprisa) |
| `"value"` (o `"operand"`) | `value` | el valor | `1` | -64–64 |
| `"velocity"` | `min` | valor con velocidad 0 | `0` | -64–64 |
|  | `max` | valor con velocidad 1 | `1` | -64–64 |
|  | `clamp` | en vez de escalar, la velocidad recortada entre `min` y `max` | `false` | `true` o `false` |
| `"keytrack"` | `min` | valor en `low` | `0` | -64–64 |
|  | `max` | valor en `high` | `1` | -64–64 |
|  | `low` | nota MIDI (60, el do central; un corte sin pitch es 60) | `0` | 0–127 |
|  | `high` | nota MIDI, por encima de `low` | `127` | 0–127 |

```lua
local amen = sample("amen.wav"):slice(8)
-- Cada golpe se cierra solo y el último de cada grupo de tres suena más.
mod("pluck", {
  vol = { { "ahdsr", a = 2, d = 180, s = 0.2, r = 60 },
          { "stepper", values = { 0.6, 0.6, 1 } } },
  cutoff = { input = 0.6, { "velocity", min = 0.6, max = 1 } },
})
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."):mod("pluck")
```

### `macro(nombre, desde, hasta)`

Valor que sigue a una macro: un control de 0 a 1 que se mueve en vivo (en lugar de un número). Como `ramp` y `lfo`, va en lugar de un número, en los mismos sitios (la tabla de «Qué se puede automatizar», justo antes): con la macro a 0 vale `desde`, a 1 `hasta` (las frecuencias, en escala logarítmica). Varios parámetros pueden seguir la misma macro, cada uno con su rango, en una o en varias pistas y grupos: al moverla se mueven todos a la vez, ya, sin esperar al compás y sin clics. Se mueve desde «Macros» en la paleta o con un control MIDI (`[midi] macros` en la configuración). Empieza en 0, o en lo que diga `macro_init`; recargar el script la deja donde se haya puesto. Hay 8 macros como mucho; su número es el orden en que aparecen.

- `nombre`: nombre de la macro
- `desde`: valor con la macro a 0
- `hasta`: valor con la macro a 1

```lua
local amen = sample("amen.wav"):slice(8)
macro_init("brillo", 0.5)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  -- Una macro abre el filtro y sube la reverb a la vez.
  :fx("lowpass", { cutoff = macro("brillo", 300, 9000) })
  :send("reverb", macro("brillo", 0, 0.4))
```

### `macro_init(nombre, valor)`

Valor con el que empieza una macro (0 a 1). Lo toma al cargar el script por primera vez, y al exportar. Después la macro se queda donde se mueva en vivo, salvo que se cambie este valor en el script. Va fuera de `section()`.

- `nombre`: nombre de la macro
- `valor`: de 0 a 1

### `frozen(pista, wav [, huella])`

La pista suena desde un WAV ya renderizado (congelada), sin calcular sus efectos ni su instrumento. Lo escribe «Congelar la pista seleccionada» (paleta), que renderiza la salida de la pista tras sus efectos y antes de su volumen (una vuelta de la canción, ya con las colas de la anterior) a un WAV de 32 bits en coma flotante, y «Descongelar» lo quita: el resto del script no se toca, así que descongelar devuelve exactamente lo que había. Congelada, la pista toca ese WAV una vez por vuelta, sin fundidos, con su volumen, pan, envíos, mute, solo, curvas de mezcla y grupo de siempre; lo que la escucha por sidechain la oye igual. Lo de dentro (sus pasos, cortes, efectos, instrumento) no suena aunque se cambie: si la `huella` ya no coincide con la pista, se avisa (descongela y vuelve a congelar). Va fuera de `section()`, una vez por pista; no vale con secciones ni con choke. El WAV es relativo a la carpeta de samples, como `sample()`.

- `pista`: el nombre de la pista congelada
- `wav`: el WAV con su salida (lo escribe «Congelar»: `congelado/pista.wav`)
- `huella`: huella de la pista al congelarla (para avisar si cambia)

### `key(tónica [, modo])`

La tonalidad de la canción: la usan scale(), los grados de melody() y los pads de los instrumentos. Con ella, `scale()` sin nombre o sin tónica toma las suyas, `melody()` entiende grados (`"1 3 5 8"`) y los pads del modo tocar de un instrumento o un sintetizador tocan los grados de la escala (1-0: del grado 1 al 10) en vez de semitonos. Sin `key()`, todo suena como siempre. Va una vez, fuera de `section()` y antes de lo que la use (`scale()`, `melody()` con grados). El modo es cualquier escala de `scale()`. «Tonalidad del sample» (paleta y explorador) la propone a partir de un sample, sin aplicarla sola.

- `tónica`: de `C` a `B` con `#` o `b` (`A`, `F#`, `Bb`)
- `modo`: una escala de `scale()` (por defecto "major": "minor", "dorian"...)

```lua
key("A", "minor")
local piano = sample("amen.wav"):instrument({ root = "C4" })
-- Grados de la menor de la: 1 es A3 (la tónica más cerca de C4).
track("lead", piano):melody("1 . 3 .  5 . 3 .  1+3+5 _ _ _  -2 . 1 .")
-- La pentatónica sobre la tónica de la canción, en un corte.
local penta = scale("minor_pentatonic")
```

### `transpose(n)`

Sube (o baja) n semitonos todas las notas de la canción, de golpe. Mueve todas las notas de los instrumentos y los sintetizadores (las de `melody()`, las de `steps()` con `^`, los acordes, las de `every`), las de `melody()` en una pista de cortes, los pads de los instrumentos y la salida MIDI de esas notas. No mueve los `^` de `steps()` en una pista de cortes (la batería, o lo que da `escala:melody`): son semitonos exactos sobre el corte. Como todo cambio del script, entra entero al empezar el compás. Una nota que quedaría a más de ±36 semitonos de la raíz da error con la pista. Va una vez, fuera de `section()`; en cualquier sitio del script.

- `n`: semitonos enteros, de -24 a 24 (0: nada)

```lua
key("A", "minor")
transpose(2) -- todo en B menor
local piano = sample("amen.wav"):instrument({ root = "C4" })
track("lead", piano):melody("a3 . c4 .  e4 . c4 .  1 . 3 .  5 . 8 .")
```

### `scale([nombre [, tónica]])`

Devuelve: escala.

Una escala, para tocar melodías con un corte: sus grados se convierten en pitch. El pitch se cuenta desde el tono original del corte, que hace de do (C): con tónica `"D"` todo sube 2 semitonos. Las escalas están en la tabla de abajo; las tónicas, de `C` a `B` con `#` o `b` (`F#`, `Bb`). Con `key()`, lo que no se diga es de la tonalidad de la canción: `scale()` es su escala con su tónica y `scale("dorian")`, la dórica sobre su tónica (`key()` tiene que ir antes). `transpose()` no la mueve: sus grados son semitonos exactos sobre el corte.

- `nombre`: la escala (ver la tabla); sin ella, la de `key()`
- `tónica`: nota de partida (por defecto la de `key()` o, sin ella, "C", el tono del corte)

| Escala | Qué es | Semitonos |
| --- | --- | --- |
| `"major"` | mayor (jónica) | 0 2 4 5 7 9 11 |
| `"minor"` | menor natural (eólica) | 0 2 3 5 7 8 10 |
| `"harmonic_minor"` | menor armónica | 0 2 3 5 7 8 11 |
| `"melodic_minor"` | menor melódica (ascendente) | 0 2 3 5 7 9 11 |
| `"dorian"` | dórica | 0 2 3 5 7 9 10 |
| `"phrygian"` | frigia | 0 1 3 5 7 8 10 |
| `"lydian"` | lidia | 0 2 4 6 7 9 11 |
| `"mixolydian"` | mixolidia | 0 2 4 5 7 9 10 |
| `"locrian"` | locria | 0 1 3 5 6 8 10 |
| `"major_pentatonic"` | pentatónica mayor | 0 2 4 7 9 |
| `"minor_pentatonic"` | pentatónica menor | 0 3 5 7 10 |
| `"blues"` | blues | 0 3 5 6 7 10 |
| `"chromatic"` | cromática (cada grado, un semitono) | 0 1 2 3 4 5 6 7 8 9 10 11 |

```lua
local amen = sample("amen.wav"):slice(8)
local menor = scale("minor", "C")
-- Grados 1 3 5 3... de la escala sobre el corte 3:
-- "3^0 . 3^3 .  3^7 . 3^3 .  ..."
track("melodia", amen)
  :steps(menor:melody("1 . 3 .  5 . 3 .  8 . 7 .  5 . 3 -2", "3"))
  :gain(0.6)
```

### `escala:pitch(grado)`

Semitonos de un grado de la escala (1 es la tónica, 8 la octava). Los grados siguen hacia arriba por octavas (en una escala de 7 notas, 8 es la tónica una octava arriba) y hacia abajo con negativos (-1 es el último grado una octava abajo). El 0 no existe. Sirve para escribir pitch a mano: `"3^" .. menor:pitch(5)`.

- `grado`: número de grado (1, 2, 3...; negativos, por debajo)

```lua
local amen = sample("amen.wav"):slice(8)
local quinta = scale("major"):pitch(5) -- 7 semitonos
track("d", amen):steps("3 . . .  3^" .. quinta .. " . . .  3 . . .  3^12 . . .")
```

### `escala:melody(grados [, golpe])`

Convierte un patrón de grados en uno de pasos con pitch: "1 3 5 3" → "1^0 1^3 1^7 1^3". Cada paso de `grados` es un grado (o `.`), con los sufijos que quieras salvo `^`: `5@0.5` da el golpe con el pitch del grado 5 a medio volumen. Devuelve texto en mini-notación para `steps`.

- `grados`: pasos: grados de la escala o `.`
- `golpe`: el corte que suena (número o etiqueta; por defecto "1")

### `sample:detect_bpm()`

Tempo y compases del sample, suponiendo que es un loop de compases enteros. Devuelve dos valores, el tempo (entero si sale muy cerca de uno) y los compases, o `nil` si no se ve (sin golpes, o con un tempo fuera de 60 a 200). Mira cómo encajan los golpes en la rejilla de semicorcheas para 1, 2, 4 y 8 compases; si dos encajan igual (un break en corcheas vale a 86 y a 172), elige el más cercano a 130. Lo mismo hacen `--detect-bpm` y «Detectar el BPM del sample» de la paleta.

```lua
local amen = sample("amen.wav")
local tempo, compases = amen:detect_bpm()
bpm(tempo)
track("drums", amen:slice(8)):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

### `sample:stretch([bpm_origen])`

Devuelve: sample.

Estira el sample del tempo de origen al de la canción sin cambiar el tono. Al cargar, el sample pasa de `bpm_origen` al tempo de la canción (el de `bpm()`, el del proyecto o 120), sin cambiar el tono: un break de 140 suena a 170 y sus golpes caen en la rejilla. Sin `bpm_origen`, usa el que detecta `detect_bpm()` (si no lo ve, da error: pásalo). Los cortes se buscan en el sample original y se escalan, así que `slice(n)`, las etiquetas y los ajustes en ms (`move`, proyecto) son los de siempre. Va bien entre ×0,7 y ×1,4 (de ×0,25 a ×4 se admite). Es WSOLA por tramos de golpe a golpe: cada golpe empieza justo en su sitio y el resto se estira copiando la forma de onda; estirar mucho repite o emborrona un poco las colas largas.

- `bpm_origen`: tempo original del sample (20 a 400); sin él, el detectado

```lua
bpm(170)
-- El break está a 140: suena a 170 con el mismo tono.
local amen = sample("amen.wav"):stretch(140):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
-- O con el tempo que detecta.
local otro = sample("amen.wav"):stretch():slice(8)
```

### `sample:slice_grid(n)`

Devuelve: cortes.

Corta el sample en n partes iguales (rejilla), sin mirar los golpes. Para un break bien cuadrado (un compás en 16 o en 8) o para material sin golpes claros. Las etiquetas y los ajustes del proyecto de un sample cortado en rejilla son distintos de los de `slice(n)` (en el proyecto, el número de cortes se escribe `rejilla16`). Admite las mismas opciones que `slice` (`zero_cross`); en rejilla es donde más se nota, porque las divisiones caen en cualquier punto de la onda.

- `n`: partes (1 a 64)
- `opciones`: tabla con `zero_cross` (la de `slice`)

```lua
local amen = sample("amen.wav"):slice_grid(16)
track("drums", amen):steps("1 2 3 4  5 6 7 8  9 10 11 12  13 14 15 16")
-- La misma rejilla, con cada inicio en el cruce por cero más cercano
-- (a no más de 3 ms): sin clics al empezar cada parte.
local limpio = sample("amen.wav"):slice_grid(16, { zero_cross = 3 })
```

### `sample:instrument([opciones])`

Devuelve: instrumento.

Toca el sample como un instrumento: notas con polifonía, ADSR y bucle sostenido. Una pista con un instrumento (`track(nombre, instrumento)`) toca notas en vez de cortes: cada golpe abre una voz sin cortar las que suenan (si no queda ninguna libre, se roba la más antigua), sube y baja con su envolvente ADSR y dura su paso más sus `_`, y luego el release. El sample suena tal cual en la nota `root`: `pista:melody("c e g e")` toca cromáticamente desde ahí, y en `steps` el pitch (`^`) son semitonos sobre la raíz (varios `^` hacen un acorde: `1^0^4^7`). Con `loop`, la nota sigue en bucle mientras dure (también en su release), con un fundido cruzado en el salto para que no haga clic: los últimos ms antes del fin del bucle se funden con los de antes de su inicio (si no hay tanto audio antes del inicio, el fundido se acorta y se avisa). Sin `loop`, la nota acaba con el sample. Al bajar mucho el tono el sample dura más (y al subir, menos): el pitch cambia la velocidad. Con `keep = true` no: cada nota conserva la duración del sample (granos alineados, como `%` en los pasos; bien hasta ±12 semitonos, más allá se avisa).

- `opciones`: tabla con `root`, `loop`, `voices`, `adsr` y `crossfade` (ver abajo)

| Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- |
| `root` | la nota en la que suena el sample tal cual (`melody` toca desde ahí); C4 es el do central. `"auto"`: su tono (YIN), con los cents corregidos; en un corte (`slice_at(i):instrument`), es lo que se hace sin `root` | `"C4"` | una nota (`"C3"`, `"F#2"`, `"Bb4"`), un número MIDI (0–127) o `"auto"` |
| `loop` | bucle sostenido `{inicio, fin}` en ms: la nota sigue en bucle mientras dure (sin él, acaba con el sample) | `nil` | dentro del sample, con el fin después del inicio |
| `voices` | notas que pueden sonar a la vez; con todas ocupadas, una nota nueva roba la más antigua | `4` | 1–16 |
| `adsr` | envolvente de cada nota `{ataque, decay, sustain, release}`: ms, ms, nivel (0–1) y ms (0 ms: el fundido mínimo de 1,5 ms) | `{ 0, 0, 1, 100 }` | ms de 0 a 10000; sustain de 0 a 1 |
| `crossfade` | fundido cruzado del salto del bucle, en ms (usa el audio de antes del inicio del bucle; si no cabe, se acorta y se avisa) | `10` | 0–1000 |
| `keep` | transponer las notas sin cambiar su duración (granos alineados, como `%` en los pasos): el sample dura lo mismo en cualquier nota; va bien hasta ±12 semitonos | `false` | `true` o `false` |
| `formant` | con `keep`, dónde quedan los formantes de las notas: 0 donde estaban (la voz no suena a ardilla al subir), n desplazados n semitonos; sin él, se mueven con la nota | `nil` | -24–24 (necesita `keep = true`) |

```lua
bpm(100)
-- El sample suena tal cual en C3; el bucle va de 200 a 600 ms.
local piano = sample("amen.wav"):instrument({
  root = "C3", loop = { 200, 600 }, voices = 4, adsr = { 5, 80, 0.7, 300 },
})
track("lead", piano):melody("c _ e _  g _ e _  c+e+g _ _ _  . . b2 .")
```

### `synth(tipo, [opciones])`

Devuelve: instrumento.

Un instrumento sintetizado, sin sample: osciladores, filtro y envolventes. Se toca como un instrumento de sample (`track(nombre, synth(...))`, `:melody()`, `scale`, los pads del modo tocar y el MIDI de entrada): el pitch de cada paso son semitonos sobre su `root`. Los parámetros continuos admiten `ramp()` y `lfo()` (se mueven también dentro de una nota, sin clics) y los efectos de la pista van detrás. En sus pasos, dos sufijos más: `!` accent (la nota suena más fuerte y más abierta) y `/` slide (la nota llega ligada desde la anterior: se desliza hasta su altura en `glide` ms sin volver a disparar las envolventes; la anterior sigue sonando hasta que llega). En `melody` van detrás de la nota: `"c!"`, `"eb/"`, `"g!/"`. Hay dos tipos, los dos monofónicos: `"acid"`, el bajo del 303 (un oscilador de sierra o cuadrada, paso bajo de 4 polos con mucha resonancia; en él, el accent también abre el filtro), y `"sub"` (o `"subbass"`), un subgrave limpio para dar profundidad (un seno por un paso bajo suave que empieza cada nota en el cruce por cero y sigue su fase de una nota a la siguiente: sin golpes al arrancar ni clics entre notas; en él, el accent es un 40 % más fuerte). Y `"subharm"`, dos osciladores con dos subs cada uno que dividen la frecuencia y el compás (ver `subharm`), `"sh101"`, un monosynth de bajo y lead (ver `sh101`), `"kick"`, un bombo (ver `kick`), y `"fm"`, síntesis FM (ver `fm`).

- `tipo`: `"acid"`, `"sub"`, `"subharm"`, `"sh101"`, `"kick"` o `"fm"`
- `opciones`: tabla con sus parámetros (ver abajo)

| Tipo | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"acid"` | `wave` | forma de onda del oscilador | `"saw"` | `"saw"` o `"square"` |
|  | `root` | la nota que suena con 0 semitonos (`melody` sin octava toca en la suya) | `"C2"` | una nota (`"C2"`, `"F#1"`) o un número MIDI (0–127) |
|  | `cutoff` | corte del filtro de 4 polos, en Hz | `400` | 20–20000 |
|  | `res` | resonancia: el pico en el corte (con 1, el filtro silba solo) | `0.7` | 0–1 |
|  | `envmod` | cuánto abre la envolvente del filtro el corte en cada nota (1: cuatro octavas) | `0.6` | 0–1 |
|  | `decay` | lo que tarda en cerrarse la envolvente del filtro, en ms | `300` | 10–5000 |
|  | `accent` | cuánto pesa el `!` de un paso: más volumen (el doble con 1), dos octavas más de filtro con un decay corto, y varios seguidos se acumulan | `0.6` | 0–1 |
|  | `dist` | saturación a la salida (0, limpio) | `0` | 0–1 |
|  | `glide` | lo que tarda el `/` de un paso en llegar a su nota, en ms | `60` | 0–1000 |
|  | `seed` | semilla de la fase del oscilador al empezar desde el silencio: con la misma, el mismo audio; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
|  | `sub` | nivel del sub: una onda a la frecuencia de la nota dividida por `sub_div`, sacada de la fase del oscilador (siempre en fase, también con glide); 0 lo apaga | `0` | 0–1 |
|  | `sub_div` | divisor de frecuencia del sub: 2 una octava abajo, 3 una octava y una quinta, 4 dos octavas... | `2` | 1–16 |
|  | `sub_wave` | forma de onda del sub: cuadrada (con PolyBLEP en sus saltos), triangular, seno o el pulso estrecho al 25 % del SH-101 (con `sub_div = 4`, dos octavas abajo) | `"square"` | `"square"`, `"tri"`, `"sine"` o `"pulse25"` |
|  | `sub_pan` | pan del sub, de potencia constante (en el centro suena igual en los dos lados) | `0` | -1–1 |
|  | `sub_drive` | saturación suave de la suma del oscilador y el sub, antes del filtro (solo con el sub sonando) | `0` | 0–1 |
| `"sub"` (o `"subbass"`) | `wave` | forma de onda: el seno es el subgrave limpio; la triangular añade algún armónico impar (se oye algo más en altavoces pequeños) | `"sine"` | `"sine"` o `"triangle"` |
|  | `root` | la nota que suena con 0 semitonos (`melody` sin octava toca en la suya); C1 son 32,7 Hz | `"C1"` | una nota (`"C1"`, `"F#1"`) o un número MIDI (0–127) |
|  | `tone` | corte del paso bajo suave (12 dB/oct, sin resonancia), en Hz: más bajo, más redondo; más alto, deja pasar los armónicos de `drive` | `250` | 40–2000 |
|  | `drive` | saturación antes del filtro: le da armónicos graves para que se oiga en altavoces pequeños (0, un seno limpio) | `0` | 0–1 |
|  | `glide` | lo que tarda el `/` de un paso en llegar a su nota, en ms | `40` | 0–1000 |
|  | `attack` | lo que tarda en subir cada nota que empieza desde el silencio, en ms (las pegadas no vuelven a subir) | `5` | 0–2000 |
|  | `release` | lo que tarda en apagarse al acabar la nota, en ms | `80` | 0–5000 |
|  | `sub` | nivel del sub: una onda a la frecuencia de la nota dividida por `sub_div`, sacada de la fase del oscilador (siempre en fase, también con glide); 0 lo apaga | `0` | 0–1 |
|  | `sub_div` | divisor de frecuencia del sub: 2 una octava abajo, 3 una octava y una quinta, 4 dos octavas... | `2` | 1–16 |
|  | `sub_wave` | forma de onda del sub: cuadrada (con PolyBLEP en sus saltos), triangular, seno o el pulso estrecho al 25 % del SH-101 (con `sub_div = 4`, dos octavas abajo) | `"square"` | `"square"`, `"tri"`, `"sine"` o `"pulse25"` |
|  | `sub_pan` | pan del sub, de potencia constante (en el centro suena igual en los dos lados) | `0` | -1–1 |
|  | `sub_drive` | saturación suave de la suma del oscilador y el sub, antes del filtro (solo con el sub sonando) | `0` | 0–1 |
| `"subharm"` | `o1` | el primer oscilador de sierra: tabla con `div`, `rdiv`, `pan` y `level` (ver la tabla de capa) | `{ div = 1, level = 1 }` | tabla de capa |
|  | `o2` | el segundo oscilador de sierra | `{ div = 1, level = 0 }` | tabla de capa |
|  | `s1` | primer sub de `o1` (su frecuencia entre `div`) | `{ div = 2, level = 0.6 }` | tabla de capa |
|  | `s2` | segundo sub de `o1` | `{ div = 3, level = 0 }` | tabla de capa |
|  | `s3` | primer sub de `o2` | `{ div = 2, level = 0 }` | tabla de capa |
|  | `s4` | segundo sub de `o2` | `{ div = 4, level = 0 }` | tabla de capa |
|  | `wave` | forma de onda de todas las capas | `"saw"` | `"saw"` o `"square"` |
|  | `root` | la nota que suena con 0 semitonos (`melody` sin octava toca en la suya) | `"C2"` | una nota (`"C2"`) o un número MIDI (0–127) |
|  | `cutoff` | corte del paso bajo de 4 polos, en Hz | `1200` | 20–20000 |
|  | `res` | resonancia del filtro | `0.3` | 0–1 |
|  | `envmod` | cuánto abre la envolvente del filtro el corte en cada nota (1: cuatro octavas) | `0.3` | 0–1 |
|  | `fdecay` | lo que tarda en cerrarse la envolvente del filtro de cada nota, en ms | `400` | 10–5000 |
|  | `glide` | lo que tarda el `/` de un paso en llegar a su nota, en ms | `0` | 0–1000 |
|  | `drive` | saturación a la salida (0, limpio) | `0` | 0–1 |
|  | `attack` | ataque de la envolvente de cada capa (la que se redispara con su `rdiv`), en ms | `2` | 0.5–2000 |
|  | `decay` | lo que tarda en apagarse cada capa tras sonar, en ms: corto, golpes; largo, notas que se solapan | `800` | 10–10000 |
|  | `voices` | notas a la vez (1: mono, las notas se ligan; más: polifónico, cada voz con sus seis capas) | `1` | 1–8 |
|  | `seed` | semilla de la fase de los osciladores al empezar desde el silencio; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
| `"sh101"` | `root` | la nota que suena con 0 semitonos (`melody` sin octava toca en la suya) | `"C2"` | una nota (`"C2"`) o un número MIDI (0–127) |
|  | `saw` | nivel de la sierra del oscilador | `1` | 0–1 |
|  | `pulse` | nivel del pulso del oscilador (la misma fase que la sierra; su ancho, `pw`) | `0` | 0–1 |
|  | `pw` | ancho del pulso (0,5 es cuadrada; más estrecho, más nasal) | `0.5` | 0.05–0.95 |
|  | `pwm_src` | qué mueve el ancho del pulso: nada (`manual`, el de `pw`), el LFO o la envolvente | `"manual"` | `"manual"`, `"lfo"` o `"env"` |
|  | `pwm_amt` | cuánto mueve su fuente el ancho del pulso (con 1, ±0,45) | `0` | 0–1 |
|  | `noise` | nivel del ruido blanco | `0` | 0–1 |
|  | `cutoff` | corte del paso bajo de 4 polos (24 dB/oct, saturación en cada etapa), en Hz | `1500` | 20–20000 |
|  | `res` | resonancia: cerca de 1 el filtro autooscila (un seno en el corte, afinado); como en el original, los graves caen al subirla | `0.3` | 0–1 |
|  | `env_amt` | cuánto abre la envolvente el corte (1: seis octavas; negativo, lo cierra) | `0.4` | -1–1 |
|  | `kbd` | seguimiento de teclado: con 1, el corte sube una octava por cada octava de la nota sobre `root` | `0` | 0–1 |
|  | `res_comp` | devuelve los graves que quita la resonancia (0, como el original; 1, todos) | `0` | 0–1 |
|  | `quality` | sobremuestreo del filtro: 2 lo pasa al doble de la frecuencia (pliega menos al saturar con resonancia alta; un 25 % más de CPU), 1 a la del motor | `2` | 1–2 |
|  | `hpf` | paso alto de un polo tras el filtro: 0 apagado; 1, 2 y 3 cortan a 80, 180 y 400 Hz | `0` | 0–3 |
|  | `a` | ataque de la envolvente (la del filtro y el VCA), en ms | `2` | 0–5000 |
|  | `d` | decay de la envolvente, en ms | `300` | 1–10000 |
|  | `s` | sustain de la envolvente (0: la nota cae hasta el silencio aunque siga) | `0.6` | 0–1 |
|  | `r` | release de la envolvente, en ms | `100` | 0–10000 |
|  | `vca` | qué abre el volumen: la envolvente (`env`) o la puerta de la nota (`gate`: suena igual mientras dura; la envolvente solo mueve el filtro) | `"env"` | `"env"` o `"gate"` |
|  | `glide` | portamento: lo que tarda en llegar a la nota, en ms (curva exponencial); según `glide_mode` | `0` | 0–2000 |
|  | `glide_mode` | cuándo desliza: nunca (`off`), siempre (`on`, también entre notas separadas) o solo en las ligadas (`auto`: una tecla con otra pulsada o un paso con `/`) | `"off"` | `"off"`, `"on"` o `"auto"` |
|  | `lfo_wave` | forma del LFO: triangular, cuadrada o un valor al azar en cada ciclo (sample & hold) | `"tri"` | `"tri"`, `"square"` o `"random"` |
|  | `lfo_rate` | velocidad del LFO, en Hz (sin `lfo_sync`) | `5` | 0.05–30 |
|  | `lfo_sync` | fija el LFO al compás: n ciclos por compás, en fase con él (0, libre a `lfo_rate`) | `0` | 0–16 |
|  | `lfo_pitch` | cuánto mueve el LFO la altura, en semitonos (vibrato; con `square`, trino) | `0` | 0–12 |
|  | `lfo_filter` | cuánto mueve el LFO el corte, en octavas | `0` | 0–4 |
|  | `drift` | deriva de afinación, lenta y mínima (con 1, hasta ±10 cents), reproducible con la semilla | `0` | 0–1 |
|  | `seed` | semilla de la fase del oscilador, el ruido, el LFO al azar y la deriva; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
|  | `sub` | nivel del sub: una onda a la frecuencia de la nota dividida por `sub_div`, sacada de la fase del oscilador (siempre en fase, también con glide); 0 lo apaga | `0` | 0–1 |
|  | `sub_div` | divisor de frecuencia del sub: 2 una octava abajo, 3 una octava y una quinta, 4 dos octavas... | `2` | 1–16 |
|  | `sub_wave` | forma de onda del sub: cuadrada (con PolyBLEP en sus saltos), triangular, seno o el pulso estrecho al 25 % del SH-101 (con `sub_div = 4`, dos octavas abajo) | `"square"` | `"square"`, `"tri"`, `"sine"` o `"pulse25"` |
|  | `sub_pan` | pan del sub, de potencia constante (en el centro suena igual en los dos lados) | `0` | -1–1 |
|  | `sub_drive` | saturación suave de la suma del oscilador y el sub, antes del filtro (solo con el sub sonando) | `0` | 0–1 |
| `"kick"` | `preset` | un sonido de partida: `techno` (seco y corto, con pegada), `sub` (largo y grave, un sub kick), `break` (click fuerte y cuerpo corto, para que corte sobre un break) o `dist` (saturado y con cuerpo); lo demás de la tabla manda sobre él | `ninguno` | `"techno"`, `"sub"`, `"break"` o `"dist"` |
|  | `root` | la nota final del golpe con 0 semitonos (`melody` sin octava toca en la suya); un paso con pitch (`x^5`) la sube | `"G1"` | una nota (`"C1"`) o un número MIDI (0–127) |
|  | `sweep` | frecuencia donde empieza el barrido de pitch de cada golpe, en Hz (de 150 a 400, un golpe con pegada; igual a la nota, sin barrido) | `240` | 20–2000 |
|  | `sweep_t` | lo que tarda el barrido en llegar a la nota, en ms (corto, un golpe seco; largo, un «piuu») | `45` | 1–1000 |
|  | `sweep_curve` | curva del barrido: 0 recta; 1, cae casi todo al principio (más pegada, menos «piuu») | `0.6` | 0–1 |
|  | `decay` | lo que tarda el volumen en caer 60 dB tras la cola, en ms | `320` | 10–5000 |
|  | `tail` | lo que se sostiene el volumen entero antes del decay, en ms (un bombo largo de sub); soltar la tecla en vivo la acaba | `0` | 0–5000 |
|  | `click` | nivel del click del ataque (ruido filtrado muy corto) | `0.3` | 0–1 |
|  | `click_t` | lo que dura el click, en ms | `3` | 1–8 |
|  | `click_tone` | centro del paso banda del click, en Hz (grave, un «toc»; agudo, un «tic») | `3500` | 200–16000 |
|  | `body` | mezcla del seno con una triangular en fase: más cuerpo (armónicos impares) sin perder el arranque en el cero | `0` | 0–1 |
|  | `drive` | saturación (tanh) del golpe y el click; con `quality = 2`, al doble de la frecuencia | `0.2` | 0–1 |
|  | `cutoff` | corte del paso bajo (12 dB/oct, sin resonancia) tras la saturación, en Hz (20000: abierto) | `20000` | 20–20000 |
|  | `level` | nivel de salida del bombo | `1` | 0–1 |
|  | `pan` | pan del bombo (potencia constante) | `0` | -1–1 |
|  | `glide` | lo que tarda un golpe ligado (`/`) en llegar a su nota, en ms | `60` | 0–1000 |
|  | `phase` | fase en que empieza cada golpe, en grados (0, el cruce por cero subiendo: sin clic; 90, el pico: un golpe más seco con algo de clic) | `0` | 0–360 |
|  | `choke` | el fundido del golpe que suena cuando llega otro, en ms (corto, sin clic) | `1.5` | 0.5–20 |
|  | `quality` | sobremuestreo del oscilador, el click y la saturación: 2 al doble (pliega menos con mucho `drive`), 1 a la frecuencia del motor (más barato) | `2` | 1–2 |
|  | `seed` | semilla del ruido del click (cada golpe usa la misma); sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
| `"fm"` | `root` | la nota que suena con 0 semitonos (`melody` sin octava toca en la suya) | `"C3"` | una nota (`"C3"`) o un número MIDI (0–127) |
|  | `preset` | un sonido de partida: `piano_e` (piano eléctrico), `campana`, `marimba`, `bajo` (bajo FM metálico, mono), `metal` (percusión metálica con frecuencias fijas) o `pad` (un pad que evoluciona); lo demás de la tabla manda sobre él | `ninguno` | `"piano_e"`, `"campana"`, `"metal"`, `"marimba"`, `"bajo"` o `"pad"` |
|  | `algoritmo` | cómo se conectan los operadores (ver los dibujos de los algoritmos): 1, dos en serie; 2, cuatro en serie; 3, rama; 4, tres a uno; 5, dos pares; 6, uno a tres; 7, aditivo | `1` | 1–7 |
|  | `ops` | los operadores, del 1 al 4: una tabla por operador con `ratio`, `fino`, `fijo`, `nivel`, `a`, `d`, `s`, `r`, `vel` y `tecla` (ver «la tabla de un operador») | `los del sonido` | de 1 a tantas tablas como operadores use el algoritmo |
|  | `level` | nivel de salida | `1` | 0–1 |
|  | `pan` | pan (potencia constante) | `0` | -1–1 |
|  | `fb` | realimentación del operador que la tiene (el de número más alto): de 0 a 0,3 calienta el modulador, hacia 0,6 da una sierra y cerca de 1 ruido | `0` | 0–1 |
|  | `cutoff` | corte del paso bajo (12 dB/oct, sin resonancia) a la salida, en Hz (20000: abierto) | `20000` | 20–20000 |
|  | `glide` | lo que tarda una nota ligada (`/`) en llegar a su altura, en ms | `0` | 0–2000 |
|  | `voices` | voces a la vez (1: mono con legato); con todas ocupadas, la nueva roba la más antigua | `8` | 1–8 |
|  | `vib_hz` | velocidad del vibrato, en Hz | `5` | 0.05–30 |
|  | `vib_prof` | profundidad del vibrato, en semitonos (0, sin vibrato) | `0` | 0–12 |
|  | `quality` | sobremuestreo de los operadores: 2 al doble de la frecuencia (pliega mucho menos con índices altos y realimentación), 1 a la del motor (más barato) | `2` | 1–2 |
|  | `vib_ret` | lo que tarda el vibrato en llegar a su profundidad desde cada nota, en ms | `0` | 0–5000 |
|  | `ratio1` | operador 1: múltiplo de la frecuencia de la nota (enteros, armónico; con decimales, inarmónico: campanas) | `1` | 0.0625–32 |
|  | `fino1` | operador 1: desafinación, en cents (unos pocos, un batido lento) | `0` | -100–100 |
|  | `fijo1` | operador 1: frecuencia fija en Hz, que no sigue la nota (percusión metálica); 0, la de la nota | `0` | 0–20000 |
|  | `nivel1` | operador 1: volumen si suena (portadora) o índice de modulación si modula (con 1, 8 radianes: brillante; poco, casi un seno) | `1` | 0–1 |
|  | `a1` | operador 1: ataque de su envolvente, en ms | `2` | 0–10000 |
|  | `d1` | operador 1: decay de su envolvente, en ms | `600` | 1–10000 |
|  | `s1` | operador 1: sustain de su envolvente | `0.5` | 0–1 |
|  | `r1` | operador 1: release de su envolvente, en ms | `300` | 0–10000 |
|  | `vel1` | operador 1: sensibilidad a la velocidad (0, igual siempre; 1, el nivel la sigue: en un modulador, más brillo al tocar fuerte) | `1` | 0–1 |
|  | `tecla1` | operador 1: seguimiento de teclado del nivel (con 1, la mitad por octava por encima de C4: las agudas, menos brillantes) | `0` | 0–1 |
|  | `ratio2` | operador 2: múltiplo de la frecuencia de la nota (enteros, armónico; con decimales, inarmónico: campanas) | `1` | 0.0625–32 |
|  | `fino2` | operador 2: desafinación, en cents (unos pocos, un batido lento) | `0` | -100–100 |
|  | `fijo2` | operador 2: frecuencia fija en Hz, que no sigue la nota (percusión metálica); 0, la de la nota | `0` | 0–20000 |
|  | `nivel2` | operador 2: volumen si suena (portadora) o índice de modulación si modula (con 1, 8 radianes: brillante; poco, casi un seno) | `0.35` | 0–1 |
|  | `a2` | operador 2: ataque de su envolvente, en ms | `2` | 0–10000 |
|  | `d2` | operador 2: decay de su envolvente, en ms | `400` | 1–10000 |
|  | `s2` | operador 2: sustain de su envolvente | `0.2` | 0–1 |
|  | `r2` | operador 2: release de su envolvente, en ms | `300` | 0–10000 |
|  | `vel2` | operador 2: sensibilidad a la velocidad (0, igual siempre; 1, el nivel la sigue: en un modulador, más brillo al tocar fuerte) | `0` | 0–1 |
|  | `tecla2` | operador 2: seguimiento de teclado del nivel (con 1, la mitad por octava por encima de C4: las agudas, menos brillantes) | `0` | 0–1 |
|  | `ratio3` | operador 3: múltiplo de la frecuencia de la nota (enteros, armónico; con decimales, inarmónico: campanas) | `1` | 0.0625–32 |
|  | `fino3` | operador 3: desafinación, en cents (unos pocos, un batido lento) | `0` | -100–100 |
|  | `fijo3` | operador 3: frecuencia fija en Hz, que no sigue la nota (percusión metálica); 0, la de la nota | `0` | 0–20000 |
|  | `nivel3` | operador 3: volumen si suena (portadora) o índice de modulación si modula (con 1, 8 radianes: brillante; poco, casi un seno) | `0` | 0–1 |
|  | `a3` | operador 3: ataque de su envolvente, en ms | `2` | 0–10000 |
|  | `d3` | operador 3: decay de su envolvente, en ms | `400` | 1–10000 |
|  | `s3` | operador 3: sustain de su envolvente | `0.2` | 0–1 |
|  | `r3` | operador 3: release de su envolvente, en ms | `300` | 0–10000 |
|  | `vel3` | operador 3: sensibilidad a la velocidad (0, igual siempre; 1, el nivel la sigue: en un modulador, más brillo al tocar fuerte) | `0` | 0–1 |
|  | `tecla3` | operador 3: seguimiento de teclado del nivel (con 1, la mitad por octava por encima de C4: las agudas, menos brillantes) | `0` | 0–1 |
|  | `ratio4` | operador 4: múltiplo de la frecuencia de la nota (enteros, armónico; con decimales, inarmónico: campanas) | `1` | 0.0625–32 |
|  | `fino4` | operador 4: desafinación, en cents (unos pocos, un batido lento) | `0` | -100–100 |
|  | `fijo4` | operador 4: frecuencia fija en Hz, que no sigue la nota (percusión metálica); 0, la de la nota | `0` | 0–20000 |
|  | `nivel4` | operador 4: volumen si suena (portadora) o índice de modulación si modula (con 1, 8 radianes: brillante; poco, casi un seno) | `0` | 0–1 |
|  | `a4` | operador 4: ataque de su envolvente, en ms | `2` | 0–10000 |
|  | `d4` | operador 4: decay de su envolvente, en ms | `400` | 1–10000 |
|  | `s4` | operador 4: sustain de su envolvente | `0.2` | 0–1 |
|  | `r4` | operador 4: release de su envolvente, en ms | `300` | 0–10000 |
|  | `vel4` | operador 4: sensibilidad a la velocidad (0, igual siempre; 1, el nivel la sigue: en un modulador, más brillo al tocar fuerte) | `0` | 0–1 |
|  | `tecla4` | operador 4: seguimiento de teclado del nivel (con 1, la mitad por octava por encima de C4: las agudas, menos brillantes) | `0` | 0–1 |
|  | `seed` | no cambia el sonido (los operadores empiezan en fase 0): está por coherencia con los demás synths | `del nombre` | entero de 0 en adelante |
| `"snare"` | `preset` | un sonido de partida: `breakcore` (seca y corta, mucho chasquido), `idm` (con caída de tono marcada), `larga` (ruido largo y brillante) o `dist` (saturada); lo demás de la tabla manda sobre él | `ninguno` | `"breakcore"`, `"idm"`, `"larga"` o `"dist"` |
|  | `root` | la nota del cuerpo (el primer seno) con 0 semitonos; un paso con pitch (`x^3`) la sube | `"F#3"` | una nota (`"C3"`) o un número MIDI (0–127) |
|  | `caida` | lo que cae el pitch del cuerpo al golpear, en semitonos (0: sin caída; 2-5, el golpe de una caja; 12 o más, un «pew») | `3` | 0–24 |
|  | `caida_t` | lo que tarda la caída en llegar a la nota, en ms | `25` | 1–200 |
|  | `cuerpo` | nivel del cuerpo (los dos senos) | `0.7` | 0–1 |
|  | `cuerpo_decay` | lo que tarda el cuerpo en caer 60 dB, en ms (el segundo seno cae en el 60 % de esto) | `110` | 10–2000 |
|  | `ratio` | frecuencia del segundo seno frente al primero (1,6: el de una caja de ritmos; 2,3, más hueco) | `1.6` | 1–4 |
|  | `cuerpo2` | nivel del segundo seno frente al primero | `0.5` | 0–1 |
|  | `snap` | nivel del chasquido (el ruido filtrado) | `0.8` | 0–1 |
|  | `snap_decay` | lo que tarda el chasquido en caer 60 dB, en ms (corto, seca; largo, una caja de sala) | `130` | 5–2000 |
|  | `snap_filtro` | corte del filtro del chasquido, en Hz (grave, «de papel»; agudo, brillante) | `1800` | 200–16000 |
|  | `snap_q` | resonancia del filtro del chasquido (con `snap_tipo = "bp"`, lo estrecha sin subirlo) | `0.2` | 0–1 |
|  | `snap_tipo` | el filtro del chasquido: `hp` (paso alto, todo lo de arriba) o `bp` (paso banda, solo alrededor del corte) | `"hp"` | `"hp"` o `"bp"` |
|  | `ruido` | reparto entre el cuerpo y el ruido: 0, solo cuerpo; 1, solo ruido; 0,5, los dos enteros | `0.5` | 0–1 |
|  | `tono_ruido` | inclinación del ruido antes de su filtro: -1, oscuro; 0, blanco; 1, brillante | `0.2` | -1–1 |
|  | `drive` | saturación (tanh) de la caja; con `quality = 2`, al doble | `0.15` | 0–1 |
|  | `cutoff` | corte del paso bajo tras la saturación, en Hz (20000: abierto) | `20000` | 20–20000 |
|  | `level` | nivel de salida | `1` | 0–1 |
|  | `pan` | pan (potencia constante) | `0` | -1–1 |
|  | `glide` | lo que tarda un golpe ligado (`/`) en llegar a su nota, en ms | `60` | 0–1000 |
|  | `choke` | el fundido del golpe que suena cuando llega otro (y, en el charles, del abierto cuando llega un cerrado), en ms | `1.5` | 0.5–20 |
|  | `quality` | sobremuestreo de los osciladores, el ruido, sus filtros y la saturación: 2 al doble (pliega menos), 1 a la frecuencia del motor (más barato) | `2` | 1–2 |
|  | `variacion` | cuánto cambia cada golpe (0: todos iguales, bit a bit; 1: el ruido, ±0,3 semitonos, ±25 % el decay, ±20 % el nivel y ±0,3 octavas los filtros del ruido), con una secuencia que sale de `seed`: la misma en cada ejecución | `0` | 0–1 |
|  | `seed` | semilla del ruido (cada golpe usa la misma sin `variacion`) y de la secuencia de la variación; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
| `"hat"` | `preset` | un sonido de partida: `metal` (cerrado y metálico, de caja de ritmos), `glitch` (de ruido y muy corto), `abierto` (largo) o `brillante` (saturado); lo demás de la tabla manda sobre él | `ninguno` | `"metal"`, `"glitch"`, `"abierto"` o `"brillante"` |
|  | `root` | la nota con la que suenan sus frecuencias tal cual; cada semitono por encima (`x^3`), todas un semitono más arriba (también los filtros) | `"C4"` | una nota (`"C3"`) o un número MIDI (0–127) |
|  | `fuente` | de dónde sale: `metal` (seis cuadradas inarmónicas), `ruido` (ruido blanco) o `mezcla` (las dos) | `"metal"` | `"metal"`, `"ruido"` o `"mezcla"` |
|  | `metal` | escala de las seis frecuencias del generador metálico (y, a medias, de los filtros): más, más agudo y más metálico | `1` | 0.25–4 |
|  | `hp` | corte del paso alto (24 dB/oct), en Hz: lo que queda por debajo apenas suena | `7000` | 200–18000 |
|  | `bp` | centro del paso banda, en Hz (dónde se concentra el sonido con `brillo` bajo) | `10000` | 200–16000 |
|  | `q` | estrechez del paso banda (más, más «tin») | `0.3` | 0–1 |
|  | `brillo` | reparto entre lo que sale del paso alto (1: brillante y abierto) y lo que sale además del paso banda (0: centrado) | `0.5` | 0–1 |
|  | `decay` | lo que tarda el cerrado en caer 60 dB, en ms | `45` | 10–2000 |
|  | `decay_abierto` | lo que tarda el abierto (`x{open}`) en caer 60 dB, en ms | `400` | 20–5000 |
|  | `ataque` | el ataque, en ms (más de 2, un golpe que entra suave) | `0.3` | 0.05–20 |
|  | `curva` | forma de la caída: 0, exponencial (cae enseguida y se arrastra); 1, se sostiene y cae al final (un charles «cortado») | `0` | 0–1 |
|  | `drive` | saturación (tanh); con `quality = 2`, al doble | `0` | 0–1 |
|  | `cutoff` | corte del paso bajo tras la saturación, en Hz (20000: abierto) | `20000` | 20–20000 |
|  | `level` | nivel de salida | `1` | 0–1 |
|  | `pan` | pan (potencia constante) | `0` | -1–1 |
|  | `glide` | lo que tarda un golpe ligado (`/`) en llegar a su nota, en ms | `60` | 0–1000 |
|  | `choke` | el fundido del golpe que suena cuando llega otro (y, en el charles, del abierto cuando llega un cerrado), en ms | `1.5` | 0.5–20 |
|  | `quality` | sobremuestreo de los osciladores, el ruido, sus filtros y la saturación: 2 al doble (pliega menos), 1 a la frecuencia del motor (más barato) | `2` | 1–2 |
|  | `variacion` | cuánto cambia cada golpe (0: todos iguales, bit a bit; 1: el ruido, ±0,3 semitonos, ±25 % el decay, ±20 % el nivel y ±0,3 octavas los filtros del ruido), con una secuencia que sale de `seed`: la misma en cada ejecución | `0` | 0–1 |
|  | `seed` | semilla del ruido (cada golpe usa la misma sin `variacion`) y de la secuencia de la variación; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
| `"clap"` | `preset` | un sonido de partida: `clasica` (cuatro ráfagas y cola media), `seca` (sin cola), `sala` (cola larga) o `dist` (saturadas); lo demás de la tabla manda sobre él | `ninguno` | `"clasica"`, `"seca"`, `"sala"` o `"dist"` |
|  | `root` | la nota con la que el paso banda está en `bp`; cada semitono por encima (`x^3`), un semitono más arriba | `"C4"` | una nota (`"C3"`) o un número MIDI (0–127) |
|  | `rafagas` | cuántas ráfagas de ruido (la última es la cola) | `4` | 1–8 |
|  | `separacion` | cada cuántos ms empieza una ráfaga | `10` | 1–40 |
|  | `decay` | lo que tarda la cola en caer 60 dB, en ms | `220` | 10–2000 |
|  | `bp` | centro del paso banda, en Hz (alrededor de 1 kHz, unas palmas; más arriba, un chasquido) | `1100` | 200–16000 |
|  | `q` | estrechez del paso banda | `0.45` | 0–1 |
|  | `drive` | saturación (tanh); con `quality = 2`, al doble | `0.1` | 0–1 |
|  | `cutoff` | corte del paso bajo tras la saturación, en Hz (20000: abierto) | `20000` | 20–20000 |
|  | `level` | nivel de salida | `1` | 0–1 |
|  | `pan` | pan (potencia constante) | `0` | -1–1 |
|  | `glide` | lo que tarda un golpe ligado (`/`) en llegar a su nota, en ms | `60` | 0–1000 |
|  | `choke` | el fundido del golpe que suena cuando llega otro (y, en el charles, del abierto cuando llega un cerrado), en ms | `1.5` | 0.5–20 |
|  | `quality` | sobremuestreo de los osciladores, el ruido, sus filtros y la saturación: 2 al doble (pliega menos), 1 a la frecuencia del motor (más barato) | `2` | 1–2 |
|  | `variacion` | cuánto cambia cada golpe (0: todos iguales, bit a bit; 1: el ruido, ±0,3 semitonos, ±25 % el decay, ±20 % el nivel y ±0,3 octavas los filtros del ruido), con una secuencia que sale de `seed`: la misma en cada ejecución | `0` | 0–1 |
|  | `seed` | semilla del ruido (cada golpe usa la misma sin `variacion`) y de la secuencia de la variación; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |
| `"tom"` | `preset` | un sonido de partida: `grave` (tom de pie), `medio` (el de por defecto), `agudo` (casi un timbal) o `electro` (el «piuu» de las cajas de ritmos); lo demás de la tabla manda sobre él | `ninguno` | `"grave"`, `"medio"`, `"agudo"` o `"electro"` |
|  | `root` | la nota final del golpe con 0 semitonos (`melody` sin octava toca en la suya); un paso con pitch (`x^5`) la sube | `"A2"` | una nota (`"C1"`) o un número MIDI (0–127) |
|  | `sweep` | frecuencia donde empieza el barrido de pitch de cada golpe, en Hz (de 150 a 400, un golpe con pegada; igual a la nota, sin barrido) | `190` | 20–2000 |
|  | `sweep_t` | lo que tarda el barrido en llegar a la nota, en ms (corto, un golpe seco; largo, un «piuu») | `70` | 1–1000 |
|  | `sweep_curve` | curva del barrido: 0 recta; 1, cae casi todo al principio (más pegada, menos «piuu») | `0.4` | 0–1 |
|  | `decay` | lo que tarda el volumen en caer 60 dB tras la cola, en ms | `380` | 10–5000 |
|  | `tail` | lo que se sostiene el volumen entero antes del decay, en ms (un tom largo de sub); soltar la tecla en vivo la acaba | `0` | 0–5000 |
|  | `click` | nivel del click del ataque (ruido filtrado muy corto) | `0.12` | 0–1 |
|  | `click_t` | lo que dura el click, en ms | `3` | 1–8 |
|  | `click_tone` | centro del paso banda del click, en Hz (grave, un «toc»; agudo, un «tic») | `2500` | 200–16000 |
|  | `body` | mezcla del seno con una triangular en fase: más cuerpo (armónicos impares) sin perder el arranque en el cero | `0.2` | 0–1 |
|  | `drive` | saturación (tanh) del golpe y el click; con `quality = 2`, al doble de la frecuencia | `0.1` | 0–1 |
|  | `cutoff` | corte del paso bajo (12 dB/oct, sin resonancia) tras la saturación, en Hz (20000: abierto) | `12000` | 20–20000 |
|  | `level` | nivel de salida del tom | `1` | 0–1 |
|  | `pan` | pan del tom (potencia constante) | `0` | -1–1 |
|  | `glide` | lo que tarda un golpe ligado (`/`) en llegar a su nota, en ms | `60` | 0–1000 |
|  | `phase` | fase en que empieza cada golpe, en grados (0, el cruce por cero subiendo: sin clic; 90, el pico: un golpe más seco con algo de clic) | `0` | 0–360 |
|  | `choke` | el fundido del golpe que suena cuando llega otro, en ms (corto, sin clic) | `1.5` | 0.5–20 |
|  | `quality` | sobremuestreo del oscilador, el click y la saturación: 2 al doble (pliega menos con mucho `drive`), 1 a la frecuencia del motor (más barato) | `2` | 1–2 |
|  | `seed` | semilla del ruido del click (cada golpe usa la misma); sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |

```lua
bpm(130)
local bass = synth("acid", { cutoff = 350, res = 0.8, envmod = 0.7, decay = 250 })
track("acid", bass)
  :melody("c c! eb c/  . c bb2 c/  g2! . c c/  eb! f/ eb c")
-- Debajo, un subgrave en C1 que sigue la tónica.
track("sub", synth("sub", { tone = 200, release = 120 }))
  :melody("c _ _ _  _ _ _ _  ab0 _ _ _  bb0 _ g0/ _")
```

### `subharm{ opciones }`

Devuelve: instrumento.

Inspirado en el Subharmonicon: seis capas que dividen la frecuencia (f/n) y el compás (1/n). Lo mismo que `synth("subharm", { ... })`. Dos osciladores de sierra (`o1`, `o2`), cada uno a la nota dividida por su `div`, y dos subs de cada uno (`s1`, `s2` de `o1`; `s3`, `s4` de `o2`), a la frecuencia de su oscilador dividida por el suyo y sacados de su fase (siempre en fase). Cada capa tiene su `pan` (de potencia constante) y su `level`, y vuelve a sonar (su envolvente, con `attack` y `decay`) cada 1/`rdiv` del compás: todas siguen el mismo reloj, así que los ritmos (3 contra 4, 5 contra 7...) vuelven a coincidir al empezar cada compás; con el transporte parado (pads, MIDI), el compás empieza con la nota. Todo pasa por un paso bajo de 4 polos. Se toca como cualquier instrumento (`melody`, pads, MIDI, `!` y `/`); sus capas cambian con el patrón, al compás.

- `opciones`: tabla con las capas (`o1`...`s4`, cada una `{ div, rdiv, pan, level }`) y el resto de parámetros (ver abajo)

| Tabla | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"capa"` | `div` | divisor de frecuencia: en `o1` y `o2`, de la nota (1 la nota, 2 una octava abajo, 3 una octava y una quinta...); en los subs, de su oscilador | `o1, o2: 1; s1: 2; s2: 3; s3: 2; s4: 4` | entero de 1 a 16 |
|  | `rdiv` | divisor rítmico: la capa vuelve a sonar (su envolvente, con `attack` y `decay`) cada 1/rdiv del compás; todas a la vez al empezar cada compás | `1` | entero de 1 a 16 |
|  | `pan` | pan de la capa, de potencia constante | `0` | -1–1 |
|  | `level` | nivel de la capa (0, callada) | `o1: 1; s1: 0.6; las demás: 0` | 0–1 |

```lua
bpm(110)
local sh = subharm{
  o1 = { div = 1, rdiv = 4, pan = -0.6 },
  s1 = { div = 3, rdiv = 3, pan = 0.5, level = 0.7 },
  cutoff = 900, res = 0.4,
}
track("sh", sh):melody("c _ _ _  _ _ _ _  eb _ _ _  g _ _ _")
```

### `sh101{ opciones }`

Devuelve: instrumento.

Monosynth de bajo y lead como el SH-101: oscilador de sierra y pulso, sub, ruido, ladder, una envolvente, LFO y portamento. Lo mismo que `synth("sh101", { ... })`. Un oscilador con la sierra (`saw`) y el pulso (`pulse`, de ancho `pw`, que mueve el LFO o la envolvente con `pwm_src` y `pwm_amt`) de la misma fase, el bloque sub (los tres del original: `sub_div = 2` y `4` con `sub_wave = "square"`, y `sub_div = 4` con `"pulse25"`) y ruido, por un paso bajo de 4 polos con saturación en cada etapa que autooscila afinado cerca de `res = 1` (`quality = 2`, por defecto, lo pasa al doble: pliega menos), y un paso alto fijo (`hpf`). Una sola envolvente (`a`, `d`, `s`, `r`, en ms) mueve el filtro (`env_amt`, negativo la invierte) y el VCA (o `vca = "gate"`). Mono con prioridad a la última nota: una tecla pulsada con otra aún abajo, o un paso con `/`, se liga (no vuelve a disparar la envolvente, solo cambia la altura); al soltarla, vuelve a la que siga pulsada. `glide` desliza según `glide_mode`. El LFO (`lfo_wave`, `lfo_rate` o `lfo_sync` al compás) va a la altura, al corte y al ancho de pulso. Por paso, `!`, `/` y el sub de la nota (`{sub=...}`).

- `opciones`: tabla con sus parámetros (ver abajo)

```lua
bpm(124)
local bass = sh101{
  saw = 0.8, pulse = 0.3, pw = 0.4, sub = 0.6, sub_div = 2,
  cutoff = 600, res = 0.7, env_amt = 0.5,
  a = 2, d = 250, s = 0, r = 100,
  glide = 80, glide_mode = "auto",
}
track("bass", bass):melody("c . c c/  eb . c . g1 . bb1 c/  . c eb f")
```

### `fm{ opciones }`

Devuelve: instrumento.

Síntesis FM: senos que se modulan la fase unos a otros (campanas, piano eléctrico, bajos metálicos). Lo mismo que `synth("fm", { ... })`. Cada operador es un seno con su frecuencia (la de la nota por su `ratio`, o fija en Hz con `fijo`), su `fino`, su `nivel` y su envolvente (`a`, `d`, `s`, `r` en ms). Las portadoras suenan (su nivel es su volumen); los moduladores desplazan la fase de otros (su nivel es el índice de modulación: más, más brillante). Un `ratio` entero da un sonido armónico; con decimales (3,5, 1,41), inarmónico: campanas y metales. El operador de número más alto tiene realimentación (`fb`). Cómo se conectan lo dice `algoritmo` (ver la tabla). Los operadores van en `ops = { { ... }, { ... } }` (el primero es el 1) o planos (`ratio2`, `nivel2`...: así se automatizan con `ramp()`, `lfo()`, lanes, macros y mandos el `nivel` y el `fino`). Polifónico (`voices`, 8 por defecto; la nueva roba la más antigua; con 1, mono con legato y `glide`), con vibrato (`vib_hz`, `vib_prof`, `vib_ret`), paso bajo a la salida (`cutoff`), `level` y `pan`. Por paso, `!` (accent), `/` (ligada) y la velocidad (`@`), que mueve el nivel de cada operador según su `vel`. `preset` parte de un sonido (`"piano_e"`, `"campana"`, `"marimba"`, `"bajo"`, `"metal"`, `"pad"`) y lo demás de la tabla manda sobre él.

- `opciones`: tabla con sus parámetros (ver abajo)


La tabla de un operador (en `ops`):

| Tabla | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"operador"` | `ratio` | múltiplo de la frecuencia de la nota (enteros, armónico; con decimales, inarmónico) | `1` | 0.0625–32 |
|  | `fino` | desafinación, en cents | `0` | -100–100 |
|  | `fijo` | frecuencia fija en Hz, que no sigue la nota; 0, la de la nota | `0` | 0–20000 |
|  | `nivel` | volumen si suena o índice de modulación si modula (con 1, 8 radianes) | `0` | 0–1 |
|  | `a` | ataque de su envolvente, en ms | `2` | 0–10000 |
|  | `d` | decay de su envolvente, en ms | `400` | 1–10000 |
|  | `s` | sustain de su envolvente | `0.2` | 0–1 |
|  | `r` | release de su envolvente, en ms | `300` | 0–10000 |
|  | `vel` | sensibilidad a la velocidad | `0` | 0–1 |
|  | `tecla` | seguimiento de teclado del nivel (con 1, la mitad por octava sobre C4) | `0` | 0–1 |


Los algoritmos (el número es el de `algoritmo`; una flecha, «modula a»; lo que sale por la derecha, suena):

```text
1. dos en serie (2 operadores; realimentación en el 2)
   2 → 1 →
2. cuatro en serie (4 operadores; realimentación en el 4)
   4 → 3 → 2 → 1 →
3. rama (4 operadores; realimentación en el 4)
   3 → 2 ┐
       4 ┴→ 1 →
4. tres a uno (4 operadores; realimentación en el 4)
   2 ┐
   3 ┼→ 1 →
   4 ┘
5. dos pares (4 operadores; realimentación en el 4)
   2 → 1 →
   4 → 3 →
6. uno a tres (4 operadores; realimentación en el 4)
     ┌→ 1 →
   4 ┼→ 2 →
     └→ 3 →
7. aditivo (4 operadores; realimentación en el 4)
   1 →
   2 →
   3 →
   4 →
```
```lua
bpm(96)
local piano = fm{
  ops = {
    { ratio = 1, nivel = 1, a = 1, d = 1800, s = 0.25, r = 400, vel = 0.8 },
    { ratio = 1, nivel = 0.35, a = 1, d = 600, s = 0.1, r = 400, vel = 0.9 },
  },
}
track("piano", piano):melody("c3+eb3+g3 _ _ _  . . . .  bb2+d3+f3 _ _ _  . . . .")
```

### `kick{ opciones }`

Devuelve: instrumento.

Bombo sintetizado, mono y barato: un seno con barrido de pitch, click, saturación y paso bajo. Lo mismo que `synth("kick", { ... })`. Un seno (con algo de triangular, `body`) cuya frecuencia cae de `sweep` Hz a la nota en `sweep_t` ms (con la curva `sweep_curve`): es lo que da el golpe; la nota es `root` (G1, 49 Hz, por defecto) o la del paso. El volumen sube en 0,3 ms, se sostiene `tail` ms y cae 60 dB en `decay` ms. Encima, un click de ruido filtrado (`click`, `click_t`, `click_tone`). Después, la saturación (`drive`; con `quality = 2`, por defecto, al doble: pliega menos), un paso alto fijo de 20 Hz contra la continua, un paso bajo (`cutoff`), `level` y `pan`. Cada golpe empieza en la misma fase (`phase`, en grados: 0 es el cruce por cero, sin clic) y corta el anterior con un fundido de `choke` ms, así todos los golpes iguales suenan igual. Suena entero aunque el paso sea corto. Por paso, `!` (accent, un 40 % más fuerte), `/` (se liga al anterior: la nota se desliza en `glide` ms sin volver a golpear), la velocidad (`@`) y, entre llaves, lo que cambia ese golpe: `{decay=...}`, `{sweep=...}`, `{sweep_t=...}`, `{tail=...}`, `{click=...}` y `{cutoff=...}` o `{lp=...}` (su paso bajo). `preset` parte de uno de sus cuatro sonidos (`"techno"`, `"sub"`, `"break"`, `"dist"`), y lo demás de la tabla manda sobre él.

- `opciones`: tabla con sus parámetros (ver abajo)

```lua
bpm(128)
local bd = kick{ root = "C1", sweep = 250, sweep_t = 40, decay = 320, click = 0.3, drive = 0.4 }
track("bombo", bd):steps("x . . .  x . . .  x . . .  x . . x{decay=120}")
```

### `snare{ opciones }`

Devuelve: instrumento.

Caja sintetizada, mono: dos senos con caída de pitch y un chasquido de ruido filtrado. Lo mismo que `synth("snare", { ... })`. El cuerpo son dos senos: el primero en la nota (`root`, F#3 por defecto, o la del paso) y el segundo a `ratio` veces, con `cuerpo2` de su nivel; los dos empiezan `caida` semitonos más arriba y bajan en `caida_t` ms (el «pew» de la caja IDM con `caida` alta). El cuerpo cae en `cuerpo_decay` ms y pesa `cuerpo`. Encima, el chasquido: ruido blanco inclinado con `tono_ruido` (-1 oscuro, 1 brillante) por un paso alto (`snap_tipo = "hp"`) o un paso banda (`"bp"`) en `snap_filtro` Hz con `snap_q`, a nivel `snap` y que cae en `snap_decay` ms (lo que más cambia el carácter: 40 es seco, 400 es una caja larga de ruido). `ruido` reparte entre cuerpo (0) y chasquido (1). Después, `drive` (con `quality = 2`, al doble), el paso alto contra la continua, `cutoff`, `level` y `pan`. Mono: un golpe corta el anterior con un fundido de `choke` ms; todos los golpes iguales suenan igual salvo con `variacion` (cambios pequeños y deterministas de golpe a golpe, desde `seed`). Por paso, `!`, `@`, `^n`, `rN` y, entre llaves, `{snap=...}`, `{snap_decay=...}`, `{caida=...}`, `{cuerpo_decay=...}`... y `{lp=...}`. `preset`: `"breakcore"`, `"idm"`, `"larga"`, `"dist"`.

- `opciones`: tabla con sus parámetros (ver abajo)

```lua
bpm(170)
local sd = snare{ preset = "breakcore", snap_decay = 70, drive = 0.3 }
track("caja", sd):steps(". . . .  x . . .  . . . .  x . xr4{vol=0.3..1} .")
```

### `hat{ opciones }`

Devuelve: instrumento.

Charles sintetizado, mono: seis cuadradas inarmónicas o ruido, cerrado y abierto con choke. Lo mismo que `synth("hat", { ... })`. La fuente (`fuente`) son seis cuadradas a frecuencias inarmónicas (`"metal"`), ruido (`"ruido"`) o las dos (`"mezcla"`); `metal` las sube o las baja (0,25 a 4: más metálico y agudo hacia arriba) y la nota (`root`, C4, o la del paso) también. Pasa por un paso alto de 24 dB/oct en `hp` Hz y un paso banda en `bp` Hz con `q`; `brillo` mezcla lo del paso alto (1) con lo del paso banda (0). El golpe sube en `ataque` ms y cae en `decay` ms (cerrado) o en `decay_abierto` ms (abierto, `{open}` en el paso), con la forma `curva` (0 exponencial, 1 más recta y cortada). Mono: un golpe cerrado corta el abierto con un fundido de `choke` ms, como en un charles de verdad; entre pistas, `pista:choke(n)`. Después, `drive`, el paso alto contra la continua, `cutoff`, `level` y `pan`; para reducir bits, `:fx("crush", ...)` de la pista. Por paso, `{open}`, `{decay=...}`, `{decay_abierto=...}`, `{metal=...}`, `{hp=...}`, `{bp=...}`, `{brillo=...}`... `preset`: `"metal"`, `"glitch"`, `"abierto"`, `"brillante"`.

- `opciones`: tabla con sus parámetros (ver abajo)

```lua
bpm(170)
local hh = hat{ preset = "metal", decay = 35, decay_abierto = 400 }
track("charles", hh):steps("x x x{open} x  x x x x  xr8{vol=0.3..1,decay=10..60} . x . x . x{open} .")
```

### `clap{ opciones }`

Devuelve: instrumento.

Palmas sintetizadas: ráfagas de ruido por un paso banda y una cola. Lo mismo que `synth("clap", { ... })`. `rafagas` golpes cortos de ruido separados `separacion` ms y, tras el último, una cola que cae en `decay` ms; todo por un paso banda en `bp` Hz con `q` (la nota, `root` C4 o la del paso, lo sube o lo baja). `tono_ruido` inclina el ruido. Después, `drive`, `cutoff`, `level` y `pan`; mono, con `choke` y `variacion` como la caja. Por paso, `{rafagas=...}`, `{separacion=...}`, `{decay=...}`, `{bp=...}`, `{q=...}`, `{lp=...}`. `preset`: `"clasica"`, `"seca"`, `"sala"`, `"dist"`.

- `opciones`: tabla con sus parámetros (ver abajo)

```lua
bpm(128)
track("palmas", clap{ preset = "clasica" }):steps(". . . .  x . . .  . . . .  x . . .")
```

### `tom{ opciones }`

Devuelve: instrumento.

Tom sintetizado: la voz del bombo con rangos y sonidos de tom. Lo mismo que `synth("tom", { ... })`: la voz de `kick{...}` (seno con barrido, click, saturación y paso bajo) con los mismos parámetros y valores de partida de tom (`root` A2, barrido más alto y largo, cola más larga). Por paso, las llaves del bombo. `preset`: `"grave"`, `"medio"`, `"agudo"`, `"electro"`.

- `opciones`: tabla con sus parámetros (ver abajo)

```lua
bpm(170)
local t = tom{ preset = "medio" }
track("toms", t):steps(". . . .  . . . .  . . . .  x^7 x^3 x x^-5")
```

### `sample:slice(n | cortes [, opciones])`

Devuelve: cortes.

Corta el sample en sus n golpes más fuertes, o en los cortes de una tabla. Con un número, busca los golpes: si hay menos, devuelve menos cortes; usa el detector por flujo espectral con 40 ms de separación mínima, y cada corte acaba donde empieza el siguiente. Con una tabla, `{ {inicio, fin}, ... }` en ms del sample (sin estirar), cada corte tiene su propio inicio y su propio final, en el orden de la tabla (el primero es el 1): pueden dejar huecos entre ellos o solaparse, y cada uno dura al menos 1 ms y cabe en el sample (si no, error con el número del corte, y sigue sonando lo anterior). Un tercer valor le pone nombre: `{0, 120, "kick"}`. Es la forma que escribe la interfaz al editar los cortes en la onda (ratón o teclas): la llamada `slice(8)` pasa a la tabla con los cortes que daba, y se guarda con el script. Todo lo de un corte (`set`, `dur`, `fit`, `rev`, `bend`, `instrument`, `note`, `fx`, `warp`) usa sus límites. Con `zero_cross` (tabla de abajo), cada inicio de corte se lleva al cruce por cero más cercano, a no más de esos ms, para que el golpe no empiece en un salto (un clic); vale también para los cortes de `add`, `move` y los ajustes del proyecto. Sin la opción, los cortes son exactamente los de siempre.

- `n`: cortes a buscar (1 a 64)
- `cortes`: tabla de hasta 64 cortes `{inicio, fin}` o `{inicio, fin, "nombre"}`, en ms
- `opciones`: tabla con `zero_cross` (ver abajo)

| Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- |
| `zero_cross` | lleva cada inicio de corte al cruce por cero más cercano, a no más de estos ms (`true`: 2 ms); también los de `add`, `move` y los ajustes del proyecto | `false` | `true`, `false` o 0–50 |

```lua
local amen = sample("amen.wav"):slice(8)
local cuantos = amen:count()
track("drums", amen):steps("1 . . .  . . . .  1 . . .  . . . .")
-- Cada corte con su inicio y su final: un hueco y un solape.
local trozos = sample("amen.wav"):slice({ {0, 90, "kick"}, {120, 260}, {200, 400} })
track("trozos", trozos):steps("kick . 2 .  3 . . .  kick . . .  2 . 3 .")
```

### `cortes:count()`

Número de cortes. Puede ser menor que el pedido en `slice(n)` si el detector encontró menos golpes.

### `cortes:slice_at(i)`

Devuelve: cortes.

Solo el corte i (desde 1), como fuente de un único corte. En el patrón de la pista es `1` o `x`.

- `i`: número del corte (desde 1)

```lua
local amen = sample("amen.wav"):slice(8)
local caja = amen:slice_at(3)
track("caja", caja):steps(". . . .  x . . .  . . . .  x . . .")
```

### `cortes:note(i)`

Nota del corte i (desde 1) en cifrado americano, como "C#4". Devuelve dos valores, la nota más cercana (`"C#4"`, con sostenidos y C4 = 60, como en `melody`) y cuántos cents está por encima o por debajo (de −50 a 50), o `nil` si el corte no tiene un tono claro (un golpe de caja, ruido, silencio). Busca el periodo de 41 Hz (E1) a 2,1 kHz (C7) con YIN en ventanas a lo largo del corte, sin el ataque; si el corte tiene dos notas, da la que más suena. La vista del sample escribe la nota en cada marca y «Notas de los cortes» de la paleta las lista.

- `i`: número del corte (desde 1)

```lua
local amen = sample("amen.wav"):slice(8)
-- El bajo, en la nota del bombo (o en C1 si no tiene).
local nota = amen:note(1) or "C1"
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("sub", synth("sub", {}))
  :melody(nota .. " _ _ _  _ _ _ _  . . . .  . . . .")
```

### `cortes:range(i)`

Dónde empieza y dónde acaba el corte i (desde 1), en ms. Devuelve dos números, el inicio y el final en ms del sample (sin estirar), al microsegundo. Con los cortes del detector, el final es el inicio del siguiente; con los de una tabla, el suyo.

- `i`: número del corte (desde 1)

```lua
local amen = sample("amen.wav"):slice(8)
local desde, hasta = amen:range(3)
-- La caja, solo su primera mitad.
amen:move(3, desde, (desde + hasta) / 2)
track("drums", amen):steps("1 . 3 .  . . 3 .  1 . 3 .  . . 3 .")
```

### `cortes:set([i,] parámetros)`

Devuelve: cortes.

Forma de un corte (o de todos, sin i): ataque, cola, pan, parte que suena y bucle. Vale para todas las pistas que usan esta variable, también las definidas antes (como `:name`). Una clave desconocida da error. Los parámetros están en la tabla de abajo; los que no se dan quedan como estaban. Los números admiten `ramp()` y `lfo()`: cada golpe toma el valor de la curva al sonar (la voz los lee al nacer; en los pads, el primer extremo).

- `i`: el corte (desde 1); sin él, todos
- `parámetros`: tabla con los de la tabla de abajo

| Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- |
| `attack` | rampa de entrada, en ms (0: el fundido mínimo de 1,5 ms) | `0` | 0–2000 |
| `release` | cola al final del corte (o al cerrarse la puerta en el modo gate), en ms | `0` | 0–5000 |
| `pan` | panorama: -1 izquierda, 0 centro, 1 derecha (el lado contrario baja) | `0` | -1–1 |
| `length` | parte del corte que suena, desde su inicio (0.5: la primera mitad) | `1` | 0.01–1 |
| `play` | cómo se lee: una vez, en bucle o de ida y vuelta (los bucles suenan hasta el siguiente golpe, la puerta o el choke) | `"normal"` | `"normal"`, `"loop"` o `"pingpong"` |
| `crossfade` | con play = "loop", fundido en el salto del bucle en ms (0: salto seco); funde con lo que suena justo antes del corte o, si no hay, con lo que sigue tras él, y el bucle dura lo mismo; con fit = "loop", el de la unión del tramo | `10` | 0–1000 |
| `dur` | cuánto dura cada golpe, sin copiar el audio: ms (un número), una figura ("1/8" es una corchea, sea cual sea el compás) o compases ("2 compases"); se calcula al sonar con el tempo de ese momento. Cómo llega a esa duración lo dice fit; sin dur, lo que dure el corte | obligatorio | más de 0 y hasta 60000 ms, `"n/d"` (hasta 16 redondas) o `"n compases"` (1–16) |
| `fit` | cómo llega el corte a dur: "trim" lo recorta (con su cola, release, sin clics; si el corte acaba antes, acaba antes), "stretch" lo estira o encoge sin cambiar el tono (los granos del pitch sin cambio de duración) y "loop" repite un tramo central (loop_start a loop_end) con un fundido en la unión (crossfade) | `"trim"` | `"trim"`, `"stretch"` o `"loop"` |
| `loop_start` | con fit = "loop", dónde empieza el tramo que se repite, en ms desde el inicio del corte (por defecto, a un cuarto del corte) | obligatorio | 0 o más, antes de loop_end |
| `loop_end` | con fit = "loop", dónde acaba el tramo que se repite, en ms desde el inicio del corte (por defecto, a tres cuartos) | obligatorio | después de loop_start, dentro del corte |
| `bend` | curva de tono dentro del golpe, en semitonos: negativo cae (un bombo que baja), positivo sube; llega en bend_time ms y se queda ahí. Cambia también la velocidad de lectura, como `^` (no va con `%` ni con fit = "stretch") | `0` | -36–36 |
| `bend_time` | lo que tarda bend en llegar, en ms desde el golpe | `100` | 1–10000 |
| `rev` | el corte suena al revés en todas sus pistas y pads (como `'` en un paso) | `false` | `true` o `false` (en las llaves, `rev=1` o `rev=0`) |
| `formant` | mueve el timbre del corte sin cambiar su nota, en semitonos (la corrección de formantes de `%`, en tiempo real): vale en los golpes con `%` y en los que no llevan pitch; con `^`, los formantes se mueven con el tono (error). Manda sobre `pista:formant()`. Mejor en material tonal (voz, bajo, sintes) y entre -12 y 12 | obligatorio | -24–24 |
| `warp` | curva de tiempo dentro del corte, sin cambiar su duración ni su tono: un número es lo que suena en la mitad del tiempo (0.3: empieza despacio y acelera; 0.7, al revés) o puntos `{ {x, y}, ... }` (en la fracción x del tiempo suena la y del corte; hasta 6, crecientes). Se calcula al cargar (los granos alineados de `%`), con caché | obligatorio | un número entre 0 y 1 (sin llegar) o de 1 a 6 puntos `{x, y}` crecientes |
| `smear` | difumina el corte con granos suaves que recorren el corte con su posición al azar, mezclados con el original en esta proporción (0 nada, 1 todo granos); dura lo mismo. Se calcula al cargar, con caché. Mejor en material tonal | `0` | 0–1 |

```lua
local amen = sample("amen.wav"):slice(8)
-- El charles (corte 3), corto y sin chasquido; todos, con algo de cola.
amen:set({ release = 20 }):set(3, { attack = 2, release = 5, pan = 0.4 })
-- El corte 8, la mitad y en bucle de ida y vuelta.
amen:set(8, { length = 0.5, play = "pingpong" })
track("drums", amen):steps("1 . 3 .  2 . 3 .  1 1 3 .  2 . 3 3"):mode("gate")
```

### `cortes:mod(cuál, set)`

Devuelve: cortes.

Modulación por golpe solo en un corte (número, etiqueta o lista): manda sobre la de la pista. `set` es lo que devuelve `mod()` o su nombre. Lo llevan todas las pistas que usan la variable y sus pads; el de un paso (`3{mod=otro}`) manda sobre este.

- `cuál`: número de corte (desde 1), etiqueta o lista de ellos
- `set`: un mod set (`mod()`) o su nombre

### `cortes:mod_clear([cuál])`

Devuelve: cortes.

Quita la modulación por golpe de un corte (sin argumento, de todos).

- `cuál`: número de corte (desde 1), etiqueta o lista de ellos; sin él, todos

### `cortes:fx(cuál, nombre, parámetros)`

Devuelve: cortes.

Efecto que solo suena en un corte (o en varios): por número, etiqueta o lista. Los efectos son los de `pista:fx` (la misma tabla, con `ramp()` y `lfo()`), hasta 4 por corte, en orden. Cada golpe de ese corte pasa por ellos con su propio estado (el filtro de un golpe no arrastra el anterior) y luego por los de la pista: voz → efectos del corte → efectos de la pista → volumen de la pista → mezcla. Los demás cortes suenan exactamente igual que sin ellos. Vale para todas las pistas que usan esta variable, también las definidas antes (como `:set`), y para sus pads. `cuál` es el número del corte (desde 1), su etiqueta (ponla antes con `:name`) o una lista: `{"snare", 7}`. Una etiqueta o un corte que no existe, o un parámetro fuera de rango, da error con la línea y sigue sonando lo anterior. El EQ dinámico de un corte no admite `sidechain`. Con `:grains()` no suenan (los granos no son voces: se avisa) y un instrumento no tiene cortes que elegir (usa `pista:fx`). Con `~` en `steps` se sigue moviendo el primer filtro de la pista, no el del corte. Los envíos (`send`) son de la pista entera.

- `cuál`: número de corte (desde 1), etiqueta o lista de ellos
- `nombre`: el efecto (los de pista:fx)
- `parámetros`: tabla con los parámetros del efecto

```lua
local amen = sample("amen.wav"):slice(8)
amen:name(3, "snare"):name(1, "kick")
-- Solo la caja, sucia y con un filtro que se abre cada dos compases.
amen:fx("snare", "bitcrush", { bits = 6 })
amen:fx("snare", "lowpass", { cutoff = ramp(800, 8000, "2 compases") })
-- El bombo y el corte 7, más bajos.
amen:fx({ "kick", 7 }, "gain", { level = 0.7 })
track("drums", amen):steps("kick . snare .  3 . snare 7  kick kick snare .  7 . snare 3")
```

### `cortes:add(ms)`

Devuelve: cortes.

Añade un corte que empieza en ms (parte en dos el que lo contiene). Los cortes siguientes se corren un número. Como `move`, cambia la variable (y devuelve una copia: para seguir cambiándola, otra línea con la variable): las pistas definidas antes con ella no lo ven. Tiene que quedar a más de 1 ms de los cortes que ya hay. Desde la interfaz, «Partir el corte seleccionado» lo hace en el proyecto.

- `ms`: dónde empieza el corte nuevo, en ms desde el principio

```lua
local amen = sample("amen.wav"):slice(8)
-- Un corte más dentro del tercero, y sin la marca del sexto (que,
-- con el nuevo, es el séptimo).
amen:add(250)
amen:remove(7)
track("drums", amen):steps("1 . 3 4  5 . 6 .  7 . 8 .  1 . 3 4")
```

### `cortes:remove(i)`

Devuelve: cortes.

Quita el corte i (desde 2): el anterior se alarga hasta donde acababa este. Los cortes siguientes se corren un número. Como `move`, cambia la variable. Desde la interfaz, «Unir el corte seleccionado con el anterior» lo hace en el proyecto.

- `i`: el corte que se quita (desde 2)

### `cortes:name(i, nombre)`

Devuelve: cortes.

Pone una etiqueta al corte i para usarla en steps en vez del número. Con la etiqueta, `steps("kick . snare .")` es lo mismo que `steps("1 . 3 .")`, y admite los mismos sufijos (`kick^7@0.5`). Vale para las pistas de esa variable, también las definidas antes, y `slice_at` conserva la etiqueta de su corte. `nil` la quita. El nombre lleva letras sin tilde, números y `_`, y no puede ser un número, `x` ni acabar en `r` y un número (se confundiría con el retrigger); dos cortes no pueden llevar la misma. Las etiquetas también se pueden guardar en el proyecto (sección 1); las de `name` mandan.

- `i`: número del corte (desde 1)
- `nombre`: la etiqueta (`"kick"`, `"snare"`...), o `nil` para quitarla

```lua
local amen = sample("amen.wav"):slice(8)
amen:name(1, "kick"):name(2, "hat"):name(3, "snare")
track("drums", amen):steps("kick . hat .  snare . hat .  kick kick hat .  snare . hat^7@0.5 .")
```

### `cortes:move(i, ms [, fin])`

Devuelve: cortes.

Ajuste manual: el corte i empieza en ms (y, con fin, acaba ahí). Con cortes del detector (`slice(n)`) y sin `fin`, manda sobre el detector y el corte anterior acaba donde empieza este; tiene que quedar a más de 1 ms de sus vecinos. Con `fin`, o con cortes de una tabla (`slice({ ... })`), solo se mueve este corte: los vecinos se quedan como estaban (puede quedar un hueco o un solape), y tiene que durar al menos 1 ms y caber en el sample. Cambia la variable, así que hazlo antes de usarla en `track()`. Desde la interfaz, lo mismo se hace arrastrando en la onda o con `,` `.` `<` `>` en el modo tocar, y se escribe en la llamada `slice(...)`.

- `i`: número del corte (desde 1)
- `ms`: dónde empieza, en ms desde el principio del sample
- `fin`: dónde acaba, en ms (sin él, donde acababa; los vecinos no se mueven)

```lua
local amen = sample("amen.wav"):slice(8)
-- El charles del corte 2, un poco antes para que entre con su ataque.
amen:move(2, 205.5)
-- El corte 5, más corto, sin mover el 6.
amen:move(5, amen:range(5), amen:range(5) + 60)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

### `cortes:instrument([i,] [opciones])`

Devuelve: instrumento.

Toca un corte como un instrumento: su tono es la raíz y cada nota lo transpone. Como `sample:instrument()`, pero solo con un corte: el `i` (desde 1), o el único de `cortes:slice_at(i)` (con varios cortes y sin `i`, error). Las notas leen ese corte y nada más, con polifonía, ADSR y acordes. Sin `root`, la raíz es el tono del corte (YIN, como `cortes:note(i)`) y sus cents se corrigen: `melody("c3 e3 g3")` suena justo en esas notas. Si el corte no tiene un tono claro (un golpe de ruido), error: pon `root` a mano. Los ms de `loop` cuentan desde el inicio del corte. Por defecto transpone como un sampler clásico (tono y duración a la vez, lo mejor para bombos y cajas); con `keep = true` conserva la duración (granos alineados, mejor con material tonal). Con `loop`, sostiene notas largas.

- `i`: el corte (desde 1); sin él, los cortes tienen que ser uno (`slice_at`)
- `opciones`: la tabla de `sample:instrument()` (`root`, `loop`, `voices`, `adsr`, `crossfade`, `keep`, `formant`)

```lua
bpm(100)
local cortes = sample("amen.wav"):slice(8)
-- Sin root, la raíz es el tono del corte (YIN); un golpe de batería
-- no tiene un tono claro, así que aquí se pone a mano.
local bombo = cortes:instrument(1, { root = "C2", voices = 4 })
track("bombo", bombo):melody("c2 . g1 .  c2 . . .  eb2 . c2 .  g1 . . .")
```

### `pista:steps(texto)`

Devuelve: pista.

Patrón de la pista en mini-notación (16 pasos, o los de :length). La notación está en la sección 3. Lleva tantos pasos como la longitud de la pista (16, o la de `:length(n)`, que va antes). Los cortes que no existen dan error en esa línea. Un paso puede llevar efectos solo para su golpe entre llaves: `3{lp=800,q=4}{crush=6}` (los de `:fx`, con rampas del golpe: `{lp=200>4000:4}`).

- `texto`: pasos separados por espacios: 16, o los de :length(n)

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

### `pista:melody(notas)`

Devuelve: pista.

Patrón de notas por su nombre ("c e g e"), cromático respecto a la raíz del instrumento. Como `steps`, con notas en vez de cortes: `c`, `e`, `f#`, `bb3`... (la octava es opcional; sin ella, la de la raíz; C4 es el do central), acordes con `+` (`c+e+g`: las notas sin octava van justo por encima de la anterior), `.` silencio y `_` para alargar la nota de antes un paso. Cada nota admite los sufijos de los pasos salvo `^` (`e@0.5`, `gr2`). En una pista con instrumento la raíz es su `root`; en una de cortes, la nota C4 es el corte 1 tal cual (como en `scale`), y los acordes no valen (no hay polifonía). Con `key()`, también grados de la tonalidad: `melody("1 3 5 8")` (el 1 es la tónica más cercana a la raíz; negativos, por debajo; acordes con `+`: `1+3+5`), mezclables con notas. `transpose()` mueve todas las notas de `melody()`.

- `notas`: notas, acordes (`c+e+g`), grados con `key()` (`1 3 5`), `.` o `_`: tantas como pasos tiene la pista

```lua
local piano = sample("amen.wav"):instrument({ root = "C3", adsr = { 5, 0, 1, 200 } })
track("bajo", piano)
  :melody("c2 _ . c2  eb2 _ . f2  g2 _ _ _  bb1 _ c2 .")
  :gain(0.8)
```

### `pista:length(n)`

Devuelve: pista.

Pasos de una vuelta del patrón (16 por defecto, de 1 a 64): polirritmia entre pistas. Va antes de `:steps()`, que entonces lleva `n` pasos. Los pasos siguen siendo semicorcheas: una pista de 12 pasos da la vuelta cada 12 y se desfasa contra el compás de 16 (cada 3 compases vuelven a coincidir); una de 32 ocupa dos compases. Las vueltas van alineadas con la canción desde que arranca, aunque se recargue. En una pista así, `every`, `fill`, `chance` y `humanize` cuentan vueltas del patrón en vez de compases, y los cambios del script siguen entrando al empezar un compás.

- `n`: pasos de una vuelta (1 a 64)

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
-- 3 contra 4: un charles de 12 pasos sobre el compás de 16.
track("hats", amen):length(12):steps("3 . 3@0.5 .  3 . . 3  . 3@0.5 . .")
-- Dos compases de bombo.
track("kick", amen:slice_at(1))
  :length(32)
  :steps("x . . .  . . . .  x . . .  . . . .  x . . .  . . x .  . . . .  . . . .")
```

### `pista:gain(g)`

Devuelve: pista.

Volumen de la pista, lineal de 0 a 4. Se aplica después de los efectos. Admite `ramp()` y `lfo()`: el volumen se mueve suavizado, también dentro de un golpe.

- `g`: volumen lineal (0 a 4; 1 lo deja igual), `ramp()` o `lfo()`

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."):gain(0.7)
track("sube", amen):steps("x . x .  x . x .  x . x .  x . x ."):gain(ramp(0, 1, "8 compases"))
```

### `pista:pan(p)`

Devuelve: pista.

Pan de la pista: -1 izquierda, 0 centro, 1 derecha. Va después del volumen y antes de los envíos, con la ley de balance de los cortes (el lado contrario baja, el propio no sube). Admite `ramp()` y `lfo()`. El pan de cada corte, con `cortes:set(i, { pan = ... })`.

- `p`: de -1 a 1, `ramp()` o `lfo()`

```lua
local amen = sample("amen.wav"):slice(8)
track("hats", amen):steps("3 3 3 3  3 3 3 3  3 3 3 3  3 3 3 3"):pan(lfo("2 compases", -0.6, 0.6))
```

### `pista:swing(porcentaje)`

Devuelve: pista.

Swing: retrasa los contratiempos de semicorchea (pasos 2, 4, 6...). El porcentaje es el de las cajas de ritmos (MPC): dónde cae el contratiempo dentro de cada par de semicorcheas. 50 es recto, 54-58 un swing suave, 66 casi tresillo y 75 el máximo (el contratiempo a medio paso). Se aplica después de `every`, `chance` y `fill`, al frame exacto y igual en cada pasada.

- `porcentaje`: de 50 (recto) a 75

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 2 2 2  3 2 4 2  5 6 2 2  7 2 8 2")
  :swing(62)
```

### `pista:humanize(ms [, volumen [, semilla]])`

Devuelve: pista.

Imperfección humana: cada golpe se retrasa y se suaviza un poco al azar. Cada golpe se retrasa entre 0 y `ms` milisegundos (nunca se adelanta; como mucho, 0,9 pasos) y su volumen se multiplica por un factor entre `1 - volumen` y 1 (nunca sube). Cada compás sale distinto: la pista pasa a un ciclo de 16 compases, como con `chance`. Con `semilla`, siempre igual; sin ella, el azar de la carga (como `chance`), distinto para cada pista. Se suma al swing.

- `ms`: retraso máximo en milisegundos (0 a 100)
- `volumen`: cuánto puede bajar el volumen (0 a 1; por defecto 0)
- `semilla`: número entero; con la misma, el mismo resultado

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 2 2 2  3 2 4 2  5 6 2 2  7 2 8 2")
  :swing(56)
  :humanize(6, 0.2, 1)
```

### `pista:fill(efecto, n [, pasos [, valor]])`

Devuelve: pista.

Relleno: los últimos pasos del último compás de cada n, con un efecto. En los compases n, 2n, 3n... (contando desde 1: el último de cada grupo de n) los últimos `pasos` pasos (4 por defecto: el último tiempo) sufren el efecto. `stutter` y `roll` los rellenan con el golpe del principio del relleno (o el último antes, si ahí hay silencio). Se aplica en orden con `every` y `chance`, y alarga el ciclo como `every(n)`. Los efectos están en la tabla de abajo.

- `efecto`: el efecto (ver la tabla)
- `n`: cada cuántos compases (1 a 64)
- `pasos`: cuántos pasos del final (1 a 64, como mucho la longitud; por defecto 4)
- `valor`: el valor del efecto, si lo lleva

| Efecto | Valor | Qué hace |
| --- | --- | --- |
| `"stutter"` | retrigger, 1 a 16 (4) | Repite el último golpe en cada paso del relleno, con retrigger |
| `"roll"` | — | Como stutter, cada vez más rápido: retrigger 2, 4, 8, 16 |
| `"reverse"` | — | Invierte el sentido de los golpes del relleno |
| `"pitch"` | semitonos, -36 a 36 (12) | Sube (o baja) los golpes del relleno |
| `"mute"` | — | Silencio: un corte antes del compás siguiente |

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fill("roll", 4)
  :fill("pitch", 8, 2, 7)
```

### `pista:mute([sí])`

Devuelve: pista.

Silencia la pista (sigue avanzando, no se oye). `mute(false)` la deja sonar. Entra al empezar el compás, como cualquier cambio del script. Desde la interfaz hay además un mute en vivo, inmediato (paleta o `m` en el modo tocar), que se suma a este: la pista calla si cualquiera de los dos lo pide.

- `sí`: `true` (por defecto) silencia; `false` no

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . ."):mute()
```

### `pista:solo([sí])`

Devuelve: pista.

Pone la pista en solo: mientras alguna lo esté, solo suenan las que están en solo. Como `mute`: entra al compás y se suma al solo en vivo de la interfaz (paleta o `s` en el modo tocar). Un mute gana a un solo.

- `sí`: `true` (por defecto) la pone en solo; `false` no

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."):solo()
track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")
```

### `pista:fx(nombre, parámetros)`

Devuelve: pista.

Añade un efecto a la cadena de la pista (hasta 4, en orden). Un parámetro desconocido da error, para pillar las erratas. Los efectos y sus parámetros están en la tabla de abajo.

El filtro es un biquad de 12 dB/octava; `q = 0.707` es la respuesta más plana y valores altos resuenan en el corte. El bitcrusher reduce la resolución a `bits` y repite cada muestra `downsample` veces (reducción de la frecuencia de muestreo, sin filtro: suena sucio a propósito). El EQ tiene hasta 4 bandas en serie, cada una con su `freqN`, `gainN`, `qN` y `typeN` (`"bell"`, campana; `"lowshelf"` y `"highshelf"`, estantes que mueven todo lo que queda por debajo o por encima); una banda con `gainN = 0` no hace nada, y un EQ sin ganancias suena idéntico a no tenerlo. Al recargar con otras ganancias, el EQ va hacia ellas en unos 5 ms, sin clic. El EQ dinámico (`dyneq`) tiene una banda que escucha (un paso de banda en `freq` y `q`) y baja solo mientras lo que oye pasa de `threshold`: `1 − 1/ratio` dB por dB de más, como mucho `range`, con `attack` y `release`. Sin `sidechain` escucha la propia pista; con `sidechain = "kick"`, la salida de esa pista (tras sus efectos, antes de su volumen, aunque esté en mute o fuera del solo). Por debajo del umbral suena idéntico a no tenerlo. Todos los parámetros numéricos admiten `ramp()` y `lfo()` en lugar de un número (los tipos y el `sidechain`, no: ver «Qué se puede automatizar», tras `lfo`); el corte del primer filtro, además, puede cambiar en cada golpe con `~` en `steps` (`3~800`).

- `nombre`: el efecto (ver la tabla)
- `parámetros`: tabla con los parámetros del efecto

| Efecto | Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- | --- |
| `"filter"` | `type` | tipo de filtro | `"lowpass"` | `"lowpass"` o `"highpass"` |
|  | `cutoff` | frecuencia de corte en Hz | obligatorio | 20–20000 |
|  | `q` | resonancia | `0.707` | 0.1–20 |
| `"lowpass"` (o `"lp"`) | `cutoff` | frecuencia de corte en Hz | obligatorio | 20–20000 |
|  | `q` | resonancia | `0.707` | 0.1–20 |
| `"highpass"` (o `"hp"`) | `cutoff` | frecuencia de corte en Hz | obligatorio | 20–20000 |
|  | `q` | resonancia | `0.707` | 0.1–20 |
| `"bitcrush"` (o `"bitcrusher"`) (o `"crush"`) | `bits` | resolución | `8` | 1–16 |
|  | `downsample` | repite cada muestra n veces | `1` | 1–64 |
| `"compressor"` (o `"comp"`) | `threshold` | umbral en dB: por encima empieza a comprimir | `-18` | -60–0 |
|  | `ratio` | cuántos dB de entrada por cada dB de salida sobre el umbral | `4` | 1–20 |
|  | `attack` | ms que tarda en comprimir (corto: aplasta los ataques) | `5` | 0.1–200 |
|  | `release` | ms que tarda en soltar | `100` | 1–2000 |
|  | `makeup` | dB que se suben después, para compensar | `0` | 0–24 |
| `"distortion"` (o `"drive"`) | `drive` | ganancia antes de saturar | `4` | 1–50 |
|  | `mix` | parte saturada (1 = solo la saturada) | `1` | 0–1 |
| `"gain"` | `level` | volumen (1 = igual, 0 = silencio) | `1` | 0–4 |
| `"eq"` | `freq1` | frecuencia de la banda 1 en Hz | `100` | 20–20000 |
|  | `gain1` | dB que sube (o baja, en negativo) la banda 1; 0 la apaga | `0` | -24–24 |
|  | `q1` | ancho de la banda 1 (más q, más estrecha) | `1` | 0.1–18 |
|  | `type1` | forma de la banda 1 | `"bell"` | `"bell"`, `"lowshelf"` o `"highshelf"` |
|  | `freq2` | frecuencia de la banda 2 en Hz | `500` | 20–20000 |
|  | `gain2` | dB que sube (o baja, en negativo) la banda 2; 0 la apaga | `0` | -24–24 |
|  | `q2` | ancho de la banda 2 (más q, más estrecha) | `1` | 0.1–18 |
|  | `type2` | forma de la banda 2 | `"bell"` | `"bell"`, `"lowshelf"` o `"highshelf"` |
|  | `freq3` | frecuencia de la banda 3 en Hz | `2000` | 20–20000 |
|  | `gain3` | dB que sube (o baja, en negativo) la banda 3; 0 la apaga | `0` | -24–24 |
|  | `q3` | ancho de la banda 3 (más q, más estrecha) | `1` | 0.1–18 |
|  | `type3` | forma de la banda 3 | `"bell"` | `"bell"`, `"lowshelf"` o `"highshelf"` |
|  | `freq4` | frecuencia de la banda 4 en Hz | `8000` | 20–20000 |
|  | `gain4` | dB que sube (o baja, en negativo) la banda 4; 0 la apaga | `0` | -24–24 |
|  | `q4` | ancho de la banda 4 (más q, más estrecha) | `1` | 0.1–18 |
|  | `type4` | forma de la banda 4 | `"bell"` | `"bell"`, `"lowshelf"` o `"highshelf"` |
| `"dyneq"` | `freq` | centro de la banda en Hz (la que se escucha y la que baja) | obligatorio | 20–20000 |
|  | `q` | ancho de la banda (más q, más estrecha) | `1` | 0.1–18 |
|  | `type` | forma de la banda que baja | `"bell"` | `"bell"`, `"lowshelf"` o `"highshelf"` |
|  | `threshold` | nivel en dB de la banda (en lo que se escucha) desde el que baja | `-30` | -60–0 |
|  | `ratio` | por cada dB de más, baja 1 − 1/ratio dB | `4` | 1–20 |
|  | `range` | lo más que baja, en dB | `6` | 0–24 |
|  | `attack` | ms que tarda en bajar | `5` | 0.1–200 |
|  | `release` | ms que tarda en volver | `120` | 1–2000 |
|  | `sidechain` | pista que se escucha en vez de la propia (aunque esté en mute) | `la propia` | nombre de otra pista |
| `"duck"` | `source` | pista que dispara | obligatorio | nombre de otra pista |
|  | `mode` | qué dispara: los golpes de su secuenciador o su audio | `"pattern"` | `"pattern"` o `"audio"` |
|  | `depth` | dB que baja con cada golpe (por audio, lo más que baja) | `-9` | -60–0 |
|  | `attack` | ms que tarda en bajar | `5` | 0–500 |
|  | `release` | ms que tarda en volver (por patrón, exactos) | `180` | 1–5000 |
|  | `curve` | forma de la vuelta, por patrón | `"linear"` | `"linear"`, `"exp"` o `"smooth"` |
|  | `threshold` | por audio, nivel en dB (RMS, un seno de amplitud 1 da 0) desde el que baja | `-30` | -60–0 |
|  | `ratio` | por audio, por cada dB de más baja 1 − 1/ratio dB | `4` | 1–20 |
|  | `knee` | por audio, ancho en dB de la rodilla suave alrededor del umbral | `6` | 0–24 |
|  | `filter` | por audio, paso bajo del detector en Hz (que solo le importen los graves) | `sin filtro` | 20–20000 |
|  | `tap` | de dónde escucha a la pista que dispara: antes de su volumen (sigue en mute) o lo que se oye | `"pre"` | `"pre"` o `"post"` |
|  | `band` | solo baja lo que queda por debajo de estos Hz (cruce de 24 dB/octava) | `la pista entera` | 20–2000 |
| `"flanger"` | `mix` | parte mojada (0 = solo la seca, bit a bit; 0.5, los huecos más hondos; 1 = solo la mojada) | `0.5` | 0–1 |
|  | `rate` | velocidad del LFO, en Hz (sin `sync`) | `0.25` | 0.01–20 |
|  | `sync` | ata el LFO al compás: lo que dura un ciclo ("1/4", "3/16", "2 compases", "8 pasos") o un número n, n ciclos por compás; en fase con la canción y manda sobre `rate` | libre, a `rate` | de 1/64 de compás a 64 compases |
|  | `depth` | lo que barre el LFO por encima del retardo base, en ms | `2` | 0–10 |
|  | `delay` | retardo base, en ms (corto, metálico; largo, más cerca del chorus) | `1` | 0.1–15 |
|  | `feedback` | cuánto de la salida vuelve a la línea (negativo, con la polaridad invertida: más hueco) | `0.5` | -0.95–0.95 |
|  | `wave` | forma del LFO | `"sine"` | `"sine"` o `"tri"` |
|  | `phase` | desfase del LFO del canal derecho, en grados (0, mono; 90 o 180, más ancho) | `90` | 0–180 |
|  | `invert` | la copia retardada sale invertida (los huecos van donde estaban los picos) | `false` | `true` o `false` |
| `"phaser"` | `mix` | parte mojada (0 = solo la seca, bit a bit; 0.5, los huecos más hondos; 1 = solo la mojada) | `0.5` | 0–1 |
|  | `rate` | velocidad del LFO, en Hz (sin `sync`) | `0.5` | 0.01–20 |
|  | `sync` | ata el LFO al compás: lo que dura un ciclo ("1/4", "3/16", "2 compases", "8 pasos") o un número n, n ciclos por compás; en fase con la canción y manda sobre `rate` | libre, a `rate` | de 1/64 de compás a 64 compases |
|  | `depth` | octavas que barre el LFO a cada lado de `center` | `2` | 0–4 |
|  | `center` | centro del barrido en Hz | `800` | 50–10000 |
|  | `feedback` | cuánto de la salida vuelve a la entrada (más, huecos más marcados; negativo, en otros sitios) | `0.3` | -0.95–0.95 |
|  | `stages` | filtros paso-todo en serie: cada dos, un hueco más | `4` | 2, 4, 6, 8 o 12 |
|  | `wave` | forma del LFO | `"sine"` | `"sine"` o `"tri"` |
|  | `phase` | desfase del LFO del canal derecho, en grados (0, mono; 90 o 180, más ancho) | `90` | 0–180 |
| `"chorus"` | `mix` | parte mojada (0 = solo la seca, bit a bit; 0.5, los huecos más hondos; 1 = solo la mojada) | `0.5` | 0–1 |
|  | `rate` | velocidad del LFO, en Hz (sin `sync`) | `0.8` | 0.01–20 |
|  | `sync` | ata el LFO al compás: lo que dura un ciclo ("1/4", "3/16", "2 compases", "8 pasos") o un número n, n ciclos por compás; en fase con la canción y manda sobre `rate` | libre, a `rate` | de 1/64 de compás a 64 compases |
|  | `depth` | lo que barre el LFO por encima del retardo base, en ms | `3` | 0–10 |
|  | `delay` | retardo base, en ms | `15` | 10–30 |
|  | `voices` | copias, cada una con su LFO desfasado | `2` | entero de 1 a 4 |
|  | `wave` | forma del LFO | `"sine"` | `"sine"` o `"tri"` |
|  | `phase` | desfase del LFO del canal derecho, en grados (0, mono; 90 o 180, más ancho) | `90` | 0–180 |

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("filter", { type = "lowpass", cutoff = 3000 })
  :fx("highpass", { cutoff = 80, q = 0.9 })
  :fx("bitcrush", { bits = 6, downsample = 2 })
track("drums")
  :fx("eq", { freq1 = 300, gain1 = -3, q1 = 2, type2 = "highshelf", freq2 = 8000, gain2 = 2 })
```

### `pista:sidechain(origen [, parámetros])`

Devuelve: pista.

Sidechain: la pista baja con cada golpe (o con el audio) de otra, entera o solo sus graves. Añade a la cadena (es uno de sus 4 efectos, en el orden en que se escribe) el efecto `duck` con `source = origen`: lo mismo que `:fx("duck", { source = "kick", ... })`. Con `mode = "pattern"` (por defecto), cada golpe del secuenciador de `origen` baja la pista `depth` dB en `attack` ms (en línea recta) y la devuelve en `release` ms con su `curve`: sin detectar audio, latencia cero. Con `mode = "audio"`, un detector RMS de 10 ms escucha la salida de `origen` (con `filter`, solo lo que pasa un paso bajo en esos Hz) y, por encima de `threshold`, baja `1 − 1/ratio` dB por dB de más (rodilla suave de `knee` dB), como mucho `depth`, con `attack` y `release`. Con `band`, solo baja lo que queda por debajo de esos Hz (un cruce de 24 dB/octava): el bajo cede los graves y conserva el resto. `tap = "pre"` (por defecto) escucha a `origen` tras sus efectos y antes de su volumen: sigue disparando en mute o fuera del solo; con `tap = "post"`, lo que se oye de él: en mute no baja. Un origen puede disparar a varias pistas; en círculo (a escucha a b y b a a) es un error al cargar, y también si `origen` no existe o, por patrón, está congelado. `depth`, `attack`, `release`, `threshold`, `ratio` y `knee` admiten `ramp()`, `lfo()`, `macro()` y lanes (`pista:auto`).

- `origen`: la pista que dispara (su nombre, entre comillas)
- `parámetros`: tabla con los del efecto `duck` (menos `source`)

```lua
local amen = sample("amen.wav"):slice(8)
track("kick", amen):steps("1 . . .  1 . . .  1 . . .  1 . . .")
track("bajo", amen):steps("3 _ _ _  3 _ _ _  3 _ _ _  3 _ _ _")
  :sidechain("kick", { depth = -9, attack = 5, release = 180, band = 150 })
```

### `pista:mode(modo)`

Devuelve: pista.

"gate": cada golpe suena lo que dura su paso; "oneshot" (por defecto): el corte entero. En el modo gate la voz se cierra al acabar su paso (o su parte, con retrigger) y hace la cola del corte (`cortes:set(i, { release = ms })`, o el fundido mínimo de 1,5 ms). En one-shot el corte suena hasta su final o hasta el siguiente golpe de la pista.

- `modo`: `"gate"` u `"oneshot"`

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 1 2 2  3 3 4 4  5 5 6 6  7 7 8 8"):mode("gate")
```

### `pista:choke(grupo)`

Devuelve: pista.

Grupo de choke (1 a 16): un golpe de la pista calla a las demás del grupo. Como en las cajas de ritmos, el charles cerrado calla al abierto: ponlos en el mismo grupo. El corte callado hace el fundido mínimo (1,5 ms). Vale también para los pads del modo tocar. `choke(0)` o `choke()` lo quita.

- `grupo`: de 1 a 16 (0, ninguno)

```lua
local amen = sample("amen.wav"):slice(8)
track("abierto", amen:slice_at(3)):steps("x . . .  . . x .  x . . .  . . x ."):choke(1)
track("cerrado", amen:slice_at(5)):steps(". . x .  . . . x  . . x .  . . . x"):choke(1)
```

### `pista:midi(canal [, nota_base])`

Devuelve: pista.

Cada golpe sale también como una nota MIDI (corte 1 = nota_base, 36 por defecto). Con `--allow-midi`, las notas salen por el puerto virtual «sampler salida» (ALSA): conéctalo a Surge XT u otro synth (ver «MIDI» en la sección 2). La nota es `nota_base` más el número de corte menos 1, la velocidad sale del volumen del paso (`@`) y cada nota dura lo que su paso (o su parte, con retrigger). Una pista en mute, o fuera del solo, no manda nada. El sample sigue sonando: para oír solo el synth, `:gain(0)`. Los pads del modo tocar no mandan notas. En una pista con instrumento va sin `nota_base`: cada nota (también las de un acorde) sale a su altura, la raíz (`root`) más sus semitonos, y dura su paso y sus `_` (el release es solo del sample); una nota robada por falta de voces se apaga en ese momento.

- `canal`: canal MIDI, de 1 a 16
- `nota_base`: la nota del corte 1 (0 a 127; 36 por defecto); en un instrumento, no va

```lua
local amen = sample("amen.wav"):slice(8)
-- Una línea de bajo para el synth: el corte 1 es do (48), el 3, re.
track("bajo", amen)
  :steps("1 . . 1  . . 3 .  1 . . .  5 . 3 .")
  :midi(2, 48)
  -- Bajo, para que mande el synth (con 0, solo el synth).
  :gain(0.3)
```

### `pista:mpe{ eje = destino, ... }`

Devuelve: pista.

Expresión por nota de un sintetizador: el bend, la presión y el slide de cada nota MIDI en vivo mueven su altura, su volumen o un parámetro. Para tocar con un controlador expresivo (MPE, como un Roli Seaboard; ver «MIDI» en la sección 2) o con un teclado con aftertouch. Tres ejes: `bend` (el pitch bend de la nota, en semitonos: el rango lo dice `bend` en `[midi]`), `pressure` (la presión, de 0 a 1: aftertouch del canal o por nota) y `slide` (el CC74, deslizar en vertical, de 0 a 1). Cada uno va a `"pitch"` (semitonos), `"gain"` (el volumen de la nota: con `range = 1`, sin presión calla; con 0,5, suena a la mitad) o a un parámetro del sintetizador que la voz lea muestra a muestra (el corte, la resonancia, la saturación, el ancho de pulso...; no el glide, ni los decays, ni las voces). Como texto (`pressure = "cutoff"`) o como tabla con `range` (lo que mueve el eje entero: semitonos, octavas en el corte, unidades del parámetro en los demás) y `curve` (exponente del eje: 2 responde poco al principio y mucho al final). En el bend, el eje entero es una octava de bend (12 semitonos): `bend = "pitch"` sigue al dedo tal cual. Por defecto `range` es 12 en el bend al pitch, 2 en los demás al pitch, 1 en el volumen, 2 octavas en el corte y medio rango en los demás parámetros; `curve`, 1. Cada nota mueve solo su voz (en un sintetizador polifónico, como el `subharm` con `voices`, cada dedo la suya; en uno mono, la nota que suena), suavizado unos 8 ms. Las notas del patrón y los pads del teclado no tienen expresión: suenan como sin `:mpe`. Sin tabla (`:mpe()`), ninguno.

- `ejes`: tabla con `bend`, `pressure` y `slide`: un destino o `{ destino, range = n, curve = n }`

```lua
-- Un subharm de 6 voces para el Seaboard: cada dedo dobla su nota,
-- la presión abre su filtro y el slide le sube la resonancia.
track("tecla", subharm{ voices = 6, cutoff = 300 })
  :mpe{
    bend = "pitch",
    pressure = { "cutoff", range = 3, curve = 1.5 },
    slide = { "res", range = 0.4 },
  }
  -- Las notas del patrón suenan sin expresión.
  :melody("c . . .  . . . .  eb . . .  . . . .")
```

### `pista:grains([parámetros])`

Devuelve: pista.

Toca el sample en granos: cada golpe abre una nube sobre su corte mientras dura su paso. Cada golpe de la pista, en vez de tocar su corte, hace nacer granos de él durante su paso (y sus `_`): trozos de `size` ms con ventana de Hann, `density` por segundo, leídos desde `pos` (fracción del corte) más lo que avanza la lectura (`speed`: 1 recorre el corte a su velocidad, 0 lo congela) más hasta `jitter` ms al azar, con el pitch del paso más `pitch` más hasta `spread` semitonos al azar. Al acabar el paso no nacen más y los que suenan acaban su ventana. Todos los números admiten `ramp()` y `lfo()` (se miran al nacer cada grano). El azar sale de `seed` y de la posición de la canción: la misma canción suena igual en cada render; sin `seed`, una por pista sacada de su nombre. Hasta 32 granos a la vez por pista (`density × size`). Una pista con granos no puede ser instrumento. En el modo tocar (y con el MIDI de entrada) la tecla abre una nube mientras se mantiene: con varios cortes elige el corte de donde salen los granos, y con uno solo (lo normal en una textura) es el pitch, un semitono por tecla; el resto son los parámetros de la pista.

- `parámetros`: tabla con `size`, `density`, `pos`, `speed`, `jitter`, `pitch`, `spread` y `seed` (ver abajo)

| Parámetro | Qué es | Por defecto | Valores |
| --- | --- | --- | --- |
| `size` | duración de cada grano, en ms (admite `ramp()` y `lfo()`) | `80` | 5–1000 |
| `density` | granos que nacen por segundo; con `size`, como mucho 32 a la vez (`density × size / 1000`) | `20` | 0.5–400 |
| `pos` | de dónde se leen, en fracción del corte (0 su inicio, 1 su final) | `0` | 0–1 |
| `speed` | cuánto avanza la lectura: 1 recorre el corte a su velocidad, 0 lo congela, negativo va hacia atrás | `1` | -4–4 |
| `jitter` | desplazamiento al azar de la posición de cada grano, en ms (±) | `0` | 0–2000 |
| `pitch` | pitch de los granos en semitonos (se suma al del paso) | `0` | -24–24 |
| `spread` | desplazamiento al azar del pitch de cada grano, en semitonos (±) | `0` | 0–24 |
| `seed` | semilla del azar (`jitter`, `spread`): con la misma, la misma nube; sin ella, una sacada del nombre de la pista | `del nombre` | entero de 0 en adelante |

```lua
local amen = sample("amen.wav"):slice(8)
-- Una nube larga sobre la caja, cada vez más densa.
track("nube", amen)
  :steps("3 _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
  :grains({ size = 60, density = ramp(5, 60, "1 compás"), jitter = 20, spread = 3 })
```

### `pista:freeze([pos [, parámetros]])`

Devuelve: pista.

Congela un instante del corte y lo sostiene en granos (`grains` con `speed = 0`). Como `grains`, pero la lectura no avanza: todos los granos salen de `pos` (fracción del corte, 0 por defecto; admite `ramp()` y `lfo()` para pasearse por él), más su `jitter`. Con granos largos y solapados, un instante se convierte en un sonido sostenido mientras dure el paso y sus `_`.

- `pos`: dónde se congela, en fracción del corte (0 a 1)
- `parámetros`: la tabla de `grains`, sin `speed`

```lua
local amen = sample("amen.wav"):slice(8)
-- La cola de la caja, sostenida dos compases y una octava abajo.
track("hielo", amen)
  :length(32)
  :steps("3 _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
  :freeze(0.4, { size = 120, density = 25, jitter = 15, pitch = -12 })
```

### `pista:pitch(semitonos)`

Devuelve: pista.

Transpone todos los golpes de la pista (se suma al pitch de cada paso). Como `^` en cada paso: cambia la velocidad de lectura (y la duración); con `%` en el paso, sin cambiar la duración. Admite `ramp()` y `lfo()`: cada golpe toma el valor de la curva en el momento en que suena y lo mantiene mientras dura (una voz no cambia de velocidad a media lectura). El total, con el del paso, como mucho ±36 semitonos. Vale también en los instrumentos y en los granos.

- `semitonos`: -36 a 36, `ramp()` o `lfo()`

```lua
local amen = sample("amen.wav"):slice(8)
-- Cada golpe, un poco más agudo que el anterior durante 4 compases.
track("sube", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."):pitch(ramp(0, 12, "4 compases"))
```

### `pista:mod(set)`

Devuelve: pista.

Modulación por golpe de la pista: cada golpe (o nota de un sintetizador) arranca el mod set desde cero. `set` es lo que devuelve `mod()` o su nombre. En un sintetizador mueve la altura, el volumen, el balance y el corte de su filtro por nota; legato (`/` en un mono) sigue con el set de la nota que ya sonaba. No va en un instrumento de samples ni con granos.

- `set`: un mod set (`mod()`) o su nombre

### `pista:mod_clear()`

Devuelve: pista.

Quita la modulación por golpe de la pista (la de sus cortes y pasos sigue).

### `pista:formant(semitonos)`

Devuelve: pista.

Formantes de la pista: en los pasos con % (pitch sin cambiar la duración) 0 los deja donde estaban y n los desplaza n semitonos; en los pasos sin pitch, n cambia el timbre sin cambiar la nota. Al transponer, la envolvente del sonido sube o baja con el tono: una voz subida suena a ardilla y una caja bajada, a bombo de juguete. Con `formant(0)`, los pasos con `%` cambian de tono pero su envolvente se queda donde estaba (cada grano se analiza con LPC y se blanquea y se vuelve a colorear con la del original); con `formant(n)` se desplaza `n` semitonos por su cuenta, también en los pasos sin pitch (cambiar el timbre sin cambiar la nota ni la duración: el golpe pasa por los granos como un `%0`), con la misma regla que `formant` en `cortes:set` (que manda sobre este). Con `^` no actúa: el sonido se lee más deprisa o más despacio entero, como un sampler clásico (si no hay ningún paso en el que actúe, avisa). Recomendado entre -12 y 12: más allá aparecen artefactos; mejor en voz, bajo y sintes que en percusión o ruido. Cuesta otro 2 % de un núcleo por voz. En un instrumento va en su tabla: `sample:instrument({ keep = true, formant = 0 })`. Admite `ramp()` y `lfo()`, por golpe.

- `semitonos`: -24 a 24 (0 deja los formantes donde estaban; mejor entre -12 y 12), `ramp()` o `lfo()`

```lua
local amen = sample("amen.wav"):slice(8)
-- La caja una quinta arriba sin que encoja su cuerpo.
track("drums", amen)
  :steps("1 . 3 .  . . 3%7 .  1 1 3%-5 .  . . 3%7 .")
  :formant(0)
```

### `pista:send(bus, nivel)`

Devuelve: pista.

Manda una parte de la pista al bus de delay o de reverb (0 a 1). El envío va después del volumen, el mute y el solo de la pista: una pista en mute no suena tampoco en el delay (pero lo que ya estaba en la cola sigue). Entra con el patrón, al empezar el compás, suavizado para que no haga clic. El nivel admite `ramp()` y `lfo()`. Los parámetros de los buses, con `bus()`.

- `bus`: `"delay"` o `"reverb"`
- `nivel`: cuánto se manda (0 a 1; 0 quita el envío), `ramp()` o `lfo()`

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :send("delay", 0.3)
  :send("reverb", 0.15)
```

### `pista:every(n, función)`

Devuelve: pista.

En los compases 0, n, 2n... llama a función(compás). Como en Tidal, cuenta los compases de la canción (en una pista con `:length(n)`, las vueltas de su patrón). La función puede cambiar ese compás con los métodos de la tabla de abajo, que se pueden encadenar. Dentro de la función no se puede llamar a `track`, `bpm` ni `sample`.

- `n`: cada cuántos compases (1 a 64)
- `función`: recibe el compás (`function(c) ... end`)

| Método | Qué hace |
| --- | --- |
| `c:steps(texto)` | Sustituye los pasos del compás. |
| `c:melody(notas)` | Sustituye los pasos del compás por notas, como pista:melody. |
| `c:reverse()` | Invierte el sentido de cada golpe (lo que iba al revés vuelve al derecho). |
| `c:pitch(st)` | Pone el pitch de cada golpe (-36 a 36). |
| `c:retrig(n)` | Pone el retrigger de cada golpe (1 a 16). |
| `c:gain(g)` | Pone el volumen de cada golpe (0 a 4); no el de la pista. |

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :every(4, function(c) c:reverse() end)
```

### `pista:chance(p, efecto [, valor])`

Devuelve: pista.

Cada golpe sufre el efecto con probabilidad p. El azar se tira al cargar, para 16 compases que se repiten. Cada carga tira otra vez los dados. Los efectos están en la tabla de abajo.

`every` y `chance` se aplican en el orden en que se escriben. La pista queda como un ciclo de compases: el mínimo común múltiplo de los `every`, con 16 si hay `chance`, hasta 64 (más da error).

- `p`: probabilidad (0 a 1)
- `efecto`: el efecto (ver la tabla)
- `valor`: el valor del efecto, si lo lleva

| Efecto | Valor | Qué hace |
| --- | --- | --- |
| `"retrig"` (o `"stutter"`) | n (1 a 16) | Retrigger del golpe |
| `"reverse"` | — | Invierte su sentido |
| `"pitch"` | semitonos (-36 a 36) | Pone su pitch |
| `"gain"` | volumen (0 a 4) | Pone su volumen |
| `"mute"` | — | Lo quita |
| `"accent"` | — | Le pone accent (`!`; solo en un sintetizador) |
| `"slide"` | — | Lo liga a la nota anterior (`/`; solo en un sintetizador) |

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :chance(0.2, "retrig", 4)
  :chance(0.1, "mute")
```

### `pista:auto(parámetro, puntos [, opciones])`

Devuelve: pista.

Una lane de automatización: una curva de puntos que lleva un parámetro a lo largo de la pista, con su propia duración. Cada punto es `{posición, valor [, curva]}`: la posición en compases desde el inicio de la lane, el valor en las unidades del parámetro (o de 0 a 1 con `range`) y cómo va hacia el siguiente punto: `"linear"` (por defecto), `"exp"` (exponencial: para barridos de frecuencia), `"smooth"` (suave al salir y al llegar) o `"step"` (se queda y salta). Antes del primer punto vale el primero y después del último, el último. La lane dura `len` (por defecto, hasta el último punto redondeado a compases), independiente de la longitud del patrón: una lane de 3 compases sobre un patrón de 4 hace polirritmo de automatización. El parámetro es cualquiera que admita curvas: los de los efectos de la pista (`"cutoff"`, o `"lowpass.cutoff"` y `"2.cutoff"` para elegir efecto), `"gain"`, `"pan"`, `"send.reverb"`, `"pitch"`, `"formant"`, los del sintetizador y los de la forma de los cortes (`"bend"`, `"slice.pan"`), que se leen al nacer cada golpe. Un nombre de varios sitios va al primero y lo avisa (también como segundo valor que devuelve). Entra con el patrón al empezar el compás y se suaviza como cualquier curva: los saltos no hacen clic. El `~` de un paso manda sobre la lane del primer filtro, y lo que dice un paso en sus llaves, sobre la de la forma de su corte. Caben 32 lanes en una canción.

- `parámetro`: el nombre del parámetro: `"cutoff"`, `"lowpass.cutoff"`, `"2.q"`, `"gain"`, `"send.delay"`, `"bend"`...
- `puntos`: `{ {posición, valor [, curva]}, ... }`: posición en compases, de 1 a 64 puntos en orden
- `opciones`: tabla con `len`, `mode`, `offset`, `range`, `scale` y `rest` (ver abajo)

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("lowpass", { cutoff = 3000 })
  -- Un barrido de 4 compases que se repite; el pan va y viene en 3.
  :auto("cutoff", { {0, 200, "exp"}, {2, 8000, "exp"}, {4, 200} }, { len = "4 compases" })
  :auto("pan", { {0, -0.6, "smooth"}, {1.5, 0.6, "smooth"}, {3, -0.6} }, { len = 3 })
```

### `pista:auto_clear([parámetro])`

Devuelve: pista.

Quita la lane de ese parámetro (o todas las de la pista): vuelve a su valor fijo. El hueco que deja en la tabla de lanes se puede volver a usar.

- `parámetro`: el de `auto` (sin él, todas)

### `pista:auto_list()`

Las lanes de la pista: una tabla con `param`, `len` (compases), `mode` y `points` de cada una. Para mirarlas o copiarlas desde el script (`print`).

### `pista:punchcard([opciones])`

Devuelve: pista.

Una rejilla con los golpes (o las notas) de la pista por paso, y el cursor de lo que suena. Sale del patrón, no del audio: lo que sonará, con `every`, `chance` y `fill` ya resueltos (el mismo modelo que el piano roll). Una fila por corte o nota que suena; una columna por paso del ciclo. Va en la pestaña «visual» de la ventana principal (se elige sola al aparecer la primera). Entra con la carga; si el script falla, siguen las de antes.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."):punchcard{ size = 4 }
```

### `pista:pianoroll([opciones])`

Devuelve: pista.

Como `punchcard`, con todas las notas del rango y su nombre a la izquierda. Para melodías: una fila por nota (de la más alta a la más baja del rango que toca), con su nombre. Solo de lectura: para editar, el piano roll de la paleta.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `pista:scope([opciones])`

Devuelve: pista.

Un osciloscopio de lo que sale de la pista, con la onda quieta. El motor copia lo que sale de la pista (tras su volumen y su pan) a una cola, solo mientras haya un `scope` o un `spectrum` que lo lea (sin ellas, no copia nada); la interfaz toma una ventana de 43 ms que empieza en un cruce por cero de subida (así una señal periódica no se mueve) y la dibuja con Braille. Se enciende al compás.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 ."):scope{ size = 6 }
master():spectrum{ bands = 48 }
```

### `pista:spectrum([opciones])`

Devuelve: pista.

El espectro de lo que sale de la pista, en barras. FFT de 2048 puntos con ventana de Hann, bandas en escala logarítmica de 30 Hz a 20 kHz (de −90 a 0 dB) y una caída lenta para que no parpadee. Las muestras, como las de `scope`.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `pista:pitchwheel([opciones])`

Devuelve: pista.

Una rueda con las doce notas y cuánto suena cada una ahora. De las muestras (como `spectrum`): la energía de cada clase de nota (do, do#...) en las octavas audibles, en una rueda de doce sectores con do arriba; el más fuerte, resaltado.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `pista:spiral([opciones])`

Devuelve: pista.

La onda en espiral: cada vuelta, un ciclo de la nota más fuerte. De las muestras: la señal enrollada en una espiral cuyo periodo es el de la nota más fuerte (la de `pitchwheel`); con una nota estable, la espiral se queda quieta.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `pista:viz_off()`

Devuelve: pista.

Quita las visualizaciones de la pista. Las demás siguen. Para quitarlas todas, `viz_off()`.

### `master():scope([opciones])`

Devuelve: master.

Un osciloscopio de lo que sale del master, con la onda quieta. Lo que sale de la mezcla, tras el limitador (lo que se oye). Se enciende al compás.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `master():spectrum([opciones])`

Devuelve: master.

El espectro de lo que sale del master, en barras. Lo que sale de la mezcla, tras el limitador (lo que se oye). Las muestras, como las de `scope`.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `master():pitchwheel([opciones])`

Devuelve: master.

Una rueda con las doce notas y cuánto suena cada una ahora. Lo que sale de la mezcla, tras el limitador (lo que se oye). De las muestras (como `spectrum`): la energía de cada clase de nota (do, do#...) en las octavas audibles, en una rueda de doce sectores con do arriba; el más fuerte, resaltado.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `master():spiral([opciones])`

Devuelve: master.

La onda en espiral: cada vuelta, un ciclo de la nota más fuerte. Lo que sale de la mezcla, tras el limitador (lo que se oye). De las muestras: la señal enrollada en una espiral cuyo periodo es el de la nota más fuerte (la de `pitchwheel`); con una nota estable, la espiral se queda quieta.

- `opciones`: `size` (filas) y, en `spectrum`, `bands` (ver abajo)

### `master():viz_off()`

Devuelve: master.

Quita las visualizaciones del master. Las de las pistas siguen.

### Snippets

Trozos de script con campos para rellenar. Se insertan desde el autocompletado (escribiendo su nombre al inicio de una línea) o desde la paleta de comandos; Tab salta de un campo al siguiente.

| Snippet | Qué inserta |
| --- | --- |
| `amen` | Tempo, el break cortado y una pista que lo toca en orden. |
| `fill` | Relleno al final de cada N compases en una pista existente (roll, stutter...). |
| `ghost` | Pista de ghost notes: un golpe muy suave en contratiempos que aparece al azar. |
| `intro` | Pista de intro: pocos golpes, filtrada y más baja. |
| `euclid` | Pista con un ritmo euclídeo (k golpes repartidos en n pasos). |
| `melodia` | Melodía con un corte sobre una escala: grados que se convierten en pitch. |
| `polirritmo` | Pista de otra longitud (12 pasos contra el compás de 16): polirritmia. |
| `barrido` | Filtro que se abre poco a poco (ramp) y un envío a la reverb en una pista existente. |
| `groove` | Swing y humanize en una pista existente, para que no suene a máquina. |
| `instrumento` | Un sample tocado como instrumento (raíz, bucle, voces y ADSR) con una melodía. |
| `duraciones` | El mismo corte con otras duraciones: recortado, estirado sin cambiar el tono y sostenido en bucle. |
| `corte-melodia` | Un corte tocado a varias notas: su tono es la raíz (con un golpe de batería, pon root). |
| `bombo-bend` | Un bombo que cae de tono en cada golpe (bend) y otro corte al revés. |
| `warp` | Un corte que empieza despacio y acelera (warp) y otro difuminado con granos (smear). |
| `lane-barrido` | Un barrido de filtro dibujado como lane, con su propia duración (polirritmo con el patrón). |
| `lane-pan` | El pan de una pista yendo y viniendo, suave, como lane. |
| `viz-espectro` | El espectro del master, en barras, en la pestaña «visual». |
| `viz-pista` | Osciloscopio y rejilla de golpes de una pista (el scope, junto a su línea). |

`amen`:

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

`fill` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("drums")
  :fill("roll", 4)
```

`ghost` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("ghost", amen:slice_at(3))
  :steps(". x@0.2 . x@0.15  . x@0.2 x@0.1 .  . x@0.2 . x@0.15  . . x@0.2 x@0.1")
  :chance(0.4, "mute")
  :fx("lowpass", { cutoff = 4000 })
```

`intro` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("intro", amen)
  :steps("1 . . .  . . . .  1 . . .  . . . .")
  :fx("lowpass", { cutoff = 800 })
  :gain(0.8)
```

`euclid` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("hats", amen)
  :steps(euclid(5, 16, "2@0.6"))
```

`melodia` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
local escala = scale("minor", "C")
track("melodia", amen)
  :steps(escala:melody("1 . 3 .  5 . 3 .  8 . 7 .  5 . 3 .", "3"))
  :gain(0.6)
```

`polirritmo` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("tres", amen)
  :length(12)
  :steps("3 . . 3@0.5  . . 3 .  . 3@0.5 . .")
```

`barrido` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("drums")
  :fx("lowpass", { cutoff = ramp(200, 8000, "4 compases") })
  :send("reverb", 0.2)
```

`groove` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("drums")
  :swing(58)
  :humanize(6, 0.15)
```

`instrumento`:

```lua
local piano = sample("amen.wav"):instrument({
  root = "C3", loop = { 200, 600 }, voices = 4, adsr = { 5, 80, 0.7, 300 },
})
track("lead", piano)
  :melody("c _ e _  g _ e _  c+e+g _ _ _  . . . .")
```

`duraciones` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
amen:set(3, { dur = "1/16", release = 20 })
amen:set(1, { dur = "1/4", fit = "stretch" })
amen:set(2, { dur = 300, fit = "loop", loop_start = 20, loop_end = 60 })
```

`corte-melodia` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
local voz = amen:instrument(3, { root = "C3", voices = 4 })
track("voz", voz):melody("c3 . e3 .  g3 . c3+e3+g3 _  . . a2 .  g2 . . .")
```

`bombo-bend` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
amen:set(1, { bend = -12, bend_time = 180 })
amen:set(8, { rev = true })
```

`warp` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
amen:set(3, { warp = 0.3 })
amen:set(7, { smear = 0.4 })
```

`lane-barrido` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("drums")
  :fx("lowpass", { cutoff = 3000 })
  :auto("cutoff", { {0, 200, "exp"}, {3, 9000, "exp"}, {4, 200} }, { len = "4 compases" })
```

`lane-pan` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("drums")
  :auto("pan", { {0, -0.7, "smooth"}, {1, 0.7, "smooth"}, {2, -0.7} }, { len = 2 })
```

`viz-espectro`:

```lua
master():spectrum{ size = 8, bands = 48 }
```

`viz-pista` (las primeras líneas son lo que necesita tener antes):

```lua
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("drums")
  :punchcard{ size = 6 }
  :scope{ size = 2, inline = true }
```

<!-- api:fin -->

> **Usado en el tutorial:** [paso 3, Cargar un break y trocearlo](PRIMERA-CANCION.md#paso-3-cargar-un-break-y-trocearlo) (`bpm`, `sample`, `sample:detect_bpm`, `sample:slice`); [paso 4, El primer patrón de batería](PRIMERA-CANCION.md#paso-4-el-primer-patrón-de-batería) (`track`, `pista:steps`); [paso 5, Otro sample en otra pista](PRIMERA-CANCION.md#paso-5-otro-sample-en-otra-pista) (`sample:stretch`, `pista:length`, `pista:gain`, `pista:pan`); [paso 6, Efectos en un solo corte](PRIMERA-CANCION.md#paso-6-efectos-en-un-solo-corte) (`cortes:set`, `cortes:fx`); [paso 7, Efectos de pista y automatización](PRIMERA-CANCION.md#paso-7-efectos-de-pista-y-automatización) (`bus`, `ramp`, `lfo`, `pista:fx`, `pista:send`); [paso 8, Abrir un instrumento](PRIMERA-CANCION.md#paso-8-abrir-un-instrumento) (`sample:instrument`, `cortes:instrument`); [paso 9, Líneas melódicas](PRIMERA-CANCION.md#paso-9-líneas-melódicas) (`scale`, `escala:melody`, `pista:melody`); [paso 10, Efectos sobre la melodía](PRIMERA-CANCION.md#paso-10-efectos-sobre-la-melodía) (`bus`, `pista:fx`, `pista:send`); [paso 11, Un bajo que no choque con el bombo](PRIMERA-CANCION.md#paso-11-un-bajo-que-no-choque-con-el-bombo) (`priority`, `sh101`, `pista:auto`); [paso 12, Variación y estructura](PRIMERA-CANCION.md#paso-12-variación-y-estructura) (`section`, `arrange`, `variant`).

## 5. Cuantización, recarga atómica y errores

- **Todo cambio entra al empezar el siguiente compás.** Al guardar (o con
  Ctrl-L) el compás que suena termina tal cual y el nuevo empieza en su
  paso 0. Lo mismo con el tempo, el volumen y los efectos.
- **La recarga es atómica.** El script se evalúa entero en el hilo de
  control; si todo va bien, el tempo y los patrones de todas las pistas se
  envían juntos, como un lote, por una cola sin bloqueos. El motor los
  guarda aparte hasta tener el lote completo, así que nunca suena un compás
  con la mitad del cambio.
- **Si hay un error, sigue sonando lo anterior.** Sintaxis, una función mal
  llamada, notación inválida, un corte que no existe, un archivo que no
  está, un bucle infinito (se corta a los 2 s) o uno que guarda sin parar
  (se corta en 256 MB): no se envía nada al motor. Los dos límites se
  cambian en `[script]` de `config.toml`. Un fallo del propio programa al
  cargar sale igual, como «error interno del programa (no es de tu
  script)», con la línea por la que iba; cuéntalo, porque es un fallo.
- **Un sample con muestras rotas se carga igual.** Un WAV en coma flotante
  con NaN o infinitos (o valores enormes) se carga con esas muestras a 0
  (o recortadas) y la carga lo avisa con el nombre y cuántas eran. Si aun
  así algo no finito llega a la mezcla, el motor lo pone a cero, vacía la
  memoria de los efectos de esa pista, la calla (como el pánico, solo
  ella) y lo dice en el mensaje: el resto sigue sonando.
  El error aparece en el editor (borde rojo, mensaje al pie y la línea con
  fondo rojo); Ctrl-G lleva a ella. Al corregir y guardar, el cambio entra
  en el compás siguiente.
- **Las pistas conservan su sitio.** Una pista que sigue en el script
  sigue en la misma pista del motor; una que desaparece se calla en el
  compás siguiente.
- **`every` y `chance` siguen el compás de la canción**, no el de la
  recarga: `every(4)` cae en los compases 0, 4, 8... aunque recargues a
  mitad.
- **Tocar con el teclado no se cuantiza:** el modo tocar es interpretación,
  no un cambio de código.
- **Exportar no toca lo que suena:** renderiza en un motor aparte lo último
  cargado bien (si el texto tiene cambios sin cargar o con error, el
  mensaje lo avisa).

> **Usado en el tutorial:** [paso 4, El primer patrón de batería](PRIMERA-CANCION.md#paso-4-el-primer-patrón-de-batería).

## 6. Recetas para amen breaks

Las recetas usan los cortes del break sintético (1 bombo, 2 charles, 3
caja, 4 charles, 5 bombo, 6 bombo, 7 caja, 8 charles). Cada una está en
`scripts/ejemplos/`; para oírla:

```sh
scripts/render-demo.sh   # una vez, para tener renders/synth_break.wav
cargo run -p tui -- --script scripts/ejemplos/01-ritmo-basico.lua --render renders/receta.wav --bars 8
```

En `scripts/ejemplos/`, `amen.wav` es un enlace al break sintético. Para
usar tu amen sin tocar los ejemplos, haz un proyecto con
`script = scripts/ejemplos/01-ritmo-basico.lua` y `samples = <tu carpeta>`.

### Ritmo básico

El break tal cual: cada golpe en su sitio, a tempo de jungle.

```lua
-- 01-ritmo-basico.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
```

### Variación con every

Un compás de relleno cada 4 y un toque al revés cada 8.

```lua
-- 02-variacion-every.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  -- Compases 0, 4, 8...: otro patrón, más cargado al final.
  :every(4, function(c) c:steps("1 . 2 .  3 . 4 .  5 6 3 3  7 3 7 3") end)
  -- Compases 0, 8, 16...: además, todo al revés.
  :every(8, function(c) c:reverse() end)
```

### Ghost notes con chance

Una segunda pista con cajas muy suaves en los contratiempos, que aparecen y
desaparecen al azar.

```lua
-- 03-ghost-notes.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :gain(0.8)

track("ghost", amen:slice_at(3))
  :steps(". x@0.2 . x@0.15  . x@0.2 x@0.1 .  . x@0.2 . x@0.15  . . x@0.2 x@0.1")
  :chance(0.4, "mute")
  :fx("lowpass", { cutoff = 4000 })
```

### Stutter para fills

El último tiempo de cada cuatro compases se rompe en repeticiones cada vez
más rápidas; además, algún golpe suelto tartamudea.

```lua
-- 04-stutter-fills.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :every(4, function(c) c:steps("1 . 2 .  3 . 4 .  5 6 2 .  3r2 3r4 7r8 7r16") end)
  :chance(0.1, "stutter", 3)
```

### Pitch para melodías con cortes

Un solo golpe (la caja) afinado como un instrumento. Subir el pitch acorta
el golpe; bajarlo lo alarga.

```lua
-- 05-melodia-pitch.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . . .  . . . .  5 . . .  . . . .")
  :gain(0.7)

track("melodia", amen:slice_at(3))
  :steps("x . x^3 .  x^7 . x^5 .  x^12 . x^10 .  x^7 . x^3 x^-5")
  :gain(0.5)
```

### Melodías con un instrumento

Con `sample:instrument()` el sample se toca como notas: cada golpe abre una
voz sin cortar las demás, con su envolvente ADSR, y dura su paso más sus
`_` (y luego el release). `melody` escribe las notas por su nombre desde
la raíz (`root`, la nota en la que suena el sample tal cual) y `+` hace
acordes. Con `loop`, una nota larga sigue en bucle sin clic. El tracker
enseña las notas (`C3+E3+G3`, y `│` en las filas que alargan una nota) y
el panel de efectos, las voces que suenan (`♪ C3 3/4`).

```lua
bpm(96)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")

local pad = sample("amen.wav"):instrument({
  root = "C3", loop = { 300, 700 }, voices = 6, adsr = { 40, 200, 0.6, 600 },
})
track("pad", pad)
  :melody("c+eb+g _ _ _  _ _ _ _  ab2+c+eb _ _ _  bb2+d+f _ _ _")
  :gain(0.4)
```

> **Usado en el tutorial:** [paso 8, Abrir un instrumento](PRIMERA-CANCION.md#paso-8-abrir-un-instrumento).

### Un bajo ácido

`synth("acid", {...})` es un bajo del 303 sin sample: un oscilador de
sierra (o cuadrada, `wave = "square"`) por un paso bajo de 4 polos con
mucha resonancia, monofónico. Se toca como un instrumento (`melody`,
`scale`, los pads, el MIDI) y su raíz es C2, así que `melody("c eb g")`
suena en la octava de un bajo. Lo que lo hace ácido está en cada paso:
`!` es el **accent** (la nota más fuerte y el filtro más abierto, con un
decay corto; varios seguidos se acumulan y el filtro se va abriendo) y
`/` el **slide** (la nota llega ligada desde la anterior: se desliza
hasta su altura en `glide` ms y las envolventes no vuelven a empezar, así
que el filtro sigue cerrándose por donde iba). La nota de antes de un
slide suena hasta que llega la ligada, aunque llegue tarde con swing; un
slide después de un silencio es una nota normal. Los parámetros se mueven
con `ramp()` y `lfo()` sin clics, y los efectos de la pista (`:fx`) van
detrás. En el tracker, las notas salen por su nombre con sus marcas
(`C2!`, `D#2/`); en lugar del sample, su panel enseña sus parámetros (con
`∿` en los que siguen una curva) y el de efectos dice `♪ acid C2 1/1`.
Los pads del modo tocar y el MIDI de entrada lo tocan en vivo, desde la
raíz, y `:midi(canal)` manda sus notas fuera como las de un instrumento.

```lua
-- 09-bajo-acido.lua
bpm(132)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :gain(0.6)

local bass = synth("acid", {
  cutoff = 320, res = 0.82, envmod = 0.65, decay = 220, accent = 0.8,
  dist = 0.25, glide = 70,
})
track("acid", bass)
  :melody("c c! c' eb/  c . c bb1/  c! g1 . c/  eb! f/ eb c")
  :every(4, function(c) c:melody("c c! g/ c  bb1! . c c/  f! eb/ c . c! c/ eb g/") end)
  :fx("lowpass", { cutoff = lfo("8 compases", 1500, 6000) })
  :gain(0.7)
```

Para que el filtro se abra poco a poco a lo largo de la canción, una
rampa en `cutoff` (o en `envmod`): `cutoff = ramp(200, 2000, "16
compases")`. Y para variar los accents sin escribirlos, `:chance(0.3,
"accent")` (con `"slide"`, igual).

### Un subgrave limpio

`synth("sub", {...})` (o `"subbass"`) da profundidad sin ocupar los
medios: un seno por un paso bajo suave (`tone`), monofónico, con la raíz
en C1 (32,7 Hz), así que `melody("c")` ya suena en la octava del sub y
`ab0`, `bb0` y `g0` bajan de ahí. Está hecho para no hacer ruido: cada
nota que empieza desde el silencio arranca en el cruce por cero (sin el
golpe sordo que haría un seno a media onda) y sube en `attack` ms; una
nota pegada a la anterior sigue su fase, sin volver a subir (sin clic al
cambiar de altura); `/` la desliza en `glide` ms y `!` la hace un 40 %
más fuerte. Un seno puro casi no se oye en los altavoces de un portátil:
`drive` lo satura un poco *antes* del filtro, y esos armónicos graves
(los que deja pasar `tone`) lo hacen oír sin ensuciarlo por arriba; la
triangular (`wave = "triangle"`) hace algo parecido. Con un bombo, que el
sub le deje sitio: un EQ dinámico con sidechain baja sus graves mientras
pega el bombo.

```lua
-- 10-subgrave.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("kick", amen:slice_at(1))
  :steps("x . . .  . . . .  x . x .  . . . .")
  :gain(0.4)

track("drums", amen)
  :steps(". . 2 .  3 . 4 .  . 6 2 .  7 . 8 .")
  :gain(0.4)

-- Un subgrave en C1: notas largas, una ligada (/) y un accent (!).
local sub = synth("sub", { tone = 200, drive = 0.2, release = 120 })
track("sub", sub)
  :melody("c _ _ _  _ _ _ _  ab0 _ _ _  bb0! _ g0/ _")
  -- Deja sitio al bombo: sus graves bajan mientras suena.
  :fx("dyneq", { freq = 60, q = 0.7, range = 8, threshold = -30,
                 attack = 2, release = 90, sidechain = "kick" })
  :gain(0.7)
```

Para oírlo bien hacen falta unos auriculares o un altavoz con graves: en
el render, mira el medidor de la pista. `tone` y `drive` admiten `ramp()`
y `lfo()` (un sub que se va abriendo); `attack` y `release` no (la
envolvente se fija al cargar).

### Un sub dentro del bajo (bloque sub)

Cualquier sintetizador de bajo (`acid`, `sub`, `sh101`) tiene debajo un **sub**:
una onda a la frecuencia de su oscilador dividida por `sub_div` (2, una
octava abajo; 3, una octava y una quinta; 4, dos octavas...). No es otro
oscilador: sale de la fase del suyo contando cuántas veces vuelve a
empezar, así que siempre está en fase con él, también al deslizarse con
`/`. `sub` es su nivel (0, apagado: el instrumento suena exactamente como
sin él), `sub_wave` su forma (`"square"`, la de siempre, con los saltos
suavizados para que no aliase; `"tri"` o `"sine"`, más redondas),
`sub_pan` su pan (de potencia constante: abierto a un lado no pierde ni
gana fuerza) y `sub_drive` satura la suma antes del filtro. En la tabla,
`sub`, `sub_pan` y `sub_drive` admiten `ramp()` y `lfo()`; `sub_div` y
`sub_wave` no (son un entero y un nombre). Y por paso, entre llaves, lo
que cambia en esa nota: `{sub=0}` la deja sin sub, `{sub_div=3}` la baja
una quinta más.

```lua
bpm(128)
local bass = synth("acid", {
  cutoff = 500, res = 0.75, envmod = 0.5,
  sub = 0.5, sub_div = 2, sub_wave = "sine", sub_pan = 0.3,
})
track("bass", bass)
  :melody("c c! eb{sub=0} c/  . c{sub_div=3} bb1 c  g1! . c c/  eb f/{sub=0.8} eb c")
```

El tracker marca las notas con su propio sub (`C2{sub}`) y el panel del
sintetizador enseña el bloque sub solo cuando suena.

**Límites.** `sub_div` va de 1 a 16 y no se automatiza (cambiarlo a media
nota sería un salto de octava): por paso, sí. `"pulse25"` es el pulso
estrecho del SH-101 y solo tiene sentido con `sub_div = 4`. El `subharm`
no tiene bloque sub: sus subs son las capas `s1` a `s4`.

### Poliritmos de subarmónicos (subharm)

`subharm{...}` toma la idea del Subharmonicon de Moog: dos osciladores de
sierra (`o1`, `o2`) y dos subs de cada uno (`s1`, `s2` de `o1`; `s3`, `s4`
de `o2`), seis capas que dividen dos cosas. La frecuencia: cada oscilador
suena a la nota entre su `div`, y cada sub, a la de su oscilador entre el
suyo (2 una octava abajo, 3 una octava y una quinta, 4 dos octavas, 5 dos
octavas y una tercera...: la serie subarmónica). Y el tiempo: cada capa
vuelve a sonar (su envolvente, con `attack` y `decay`) cada 1/`rdiv` del
compás. Todas siguen el mismo reloj, el del compás, así que `rdiv = 3` en
una y `rdiv = 4` en otra hacen un tres contra cuatro que vuelve a coincidir
al empezar cada compás. No hay delay ni memoria de audio: es la envolvente
de cada capa la que se redispara. Cada capa tiene también su `pan` (de
potencia constante) y su `level`; todo pasa por un paso bajo de 4 polos
(`cutoff`, `res`, `envmod`, `fdecay`).

```lua
-- 11-subharm.lua
bpm(110)
local amen = sample("amen.wav"):slice(8)
track("kick", amen:slice_at(1))
  :steps("x . . .  x . . .  x . . .  x . . .")
  :gain(0.5)

-- Tres contra cuatro: o1 suena cuatro veces por compás y su sub s1 (una
-- octava y una quinta abajo), tres; s2, dos octavas abajo, una vez al
-- compás, larga.
local sh = subharm{
  o1 = { div = 1, rdiv = 4, pan = -0.5, level = 0.8 },
  s1 = { div = 3, rdiv = 3, pan = 0.5, level = 0.7 },
  s2 = { div = 4, rdiv = 1, level = 0.5 },
  cutoff = 1100, res = 0.45, envmod = 0.3, decay = 350,
}
track("sh", sh)
  :melody("c _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
  :every(2, function(c) c:melody("ab1 _ _ _  _ _ _ _  bb1 _ _ _  _ _ _ _") end)
  :gain(0.8)
```

Una nota larga deja oír el ritmo de las capas; una nota nueva las hace
sonar a todas y siguen la rejilla del compás desde ahí (también a medio
compás). Con el transporte parado (los pads o el MIDI), el compás empieza
con la nota. Las capas cambian con el patrón, al compás: un `rdiv` nuevo
entra al empezar el siguiente. El panel del sintetizador enseña las capas
que suenan (`s1 ÷3 ↻3 pan 0.5 level 0.7`).

#### Paso a paso

Para entenderlo, mejor de capa en capa. Primero, un solo oscilador que
suena cuatro veces por compás:

```lua
bpm(110)
track("sh", subharm{ o1 = { rdiv = 4 }, s1 = { level = 0 } })
  :melody("c _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
```

Su sub, una octava y una quinta abajo, tres veces por compás: ya es un
tres contra cuatro (ábrelos a los lados para oír cuál es cuál):

```lua
bpm(110)
track("sh", subharm{
  o1 = { rdiv = 4, pan = -0.6 },
  s1 = { div = 3, rdiv = 3, pan = 0.6, level = 0.7 },
})
  :melody("c _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
```

El segundo oscilador, una octava abajo, cinco contra siete con su sub, y
un `decay` más corto para que los golpes se separen:

```lua
bpm(110)
track("sh", subharm{
  o1 = { rdiv = 4, pan = -0.6 },
  s1 = { div = 3, rdiv = 3, pan = 0.6, level = 0.7 },
  o2 = { div = 2, rdiv = 5, level = 0.6 },
  s3 = { div = 3, rdiv = 7, level = 0.5 },
  decay = 250, cutoff = 1500, res = 0.4,
})
  :melody("c _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
```

Y con `voices = 3` toca acordes: cada voz con sus seis capas (cuesta
alrededor de un 1,5 % de un núcleo por voz).

**Límites.** Como mucho 8 voces (`voices`, de 1 a 8). Las capas (`div`,
`rdiv`, `pan`, `level`) no admiten `ramp()`, `lfo()` ni lanes: cambian con
el patrón, al compás; el filtro (`cutoff`, `res`...) sí. `div` y `rdiv` van
de 1 a 16. No tiene bloque sub ni `quality`.

### Un monosynth de bajo y lead (sh101)

`sh101{...}` es un monosynth como el SH-101. Un oscilador con la sierra
(`saw`) y el pulso (`pulse`, de ancho `pw`) de la misma fase, el bloque sub
con los tres modos del original (`sub_div = 2`, una octava abajo; `4`, dos;
y `4` con `sub_wave = "pulse25"`, el pulso estrecho) y ruido (`noise`). Todo
pasa por un paso bajo de 4 polos con saturación en cada etapa: cerca de
`res = 1` autooscila, un seno afinado en el corte; y como en el original,
los graves caen al subir la resonancia (`res_comp` los devuelve). Una sola
envolvente (`a`, `d`, `s`, `r`, en ms) mueve el filtro (`env_amt`;
negativo, lo cierra) y el volumen; con `vca = "gate"`, el volumen es la
puerta de la nota y la envolvente solo mueve el filtro.

Es monofónico con prioridad a la última nota. Una nota que empieza antes
de que acabe la anterior se liga: no vuelve a atacar, solo cambia de
altura. En un patrón eso es el `/` del paso; en vivo (pads, MIDI), una
tecla pulsada con otra aún abajo, y al soltarla vuelve a la que siga
pulsada. `glide` (ms) desliza según `glide_mode`: `"off"` nunca, `"on"`
siempre (también entre notas separadas) y `"auto"` solo en las ligadas.

```lua
-- 12-sh101-bajo.lua
bpm(124)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . . .  3 . . .  1 . 1 .  3 . . .")
  :gain(0.6)

-- Sierra y algo de pulso, el sub una octava abajo, resonancia alta y la
-- envolvente sin sustain: cada nota es un golpe que se cierra. Las notas
-- con / se ligan y deslizan (glide_mode = "auto").
local bass = sh101{
  saw = 0.8, pulse = 0.3, pw = 0.4, sub = 0.6, sub_div = 2,
  cutoff = 500, res = 0.7, env_amt = 0.5,
  a = 2, d = 250, s = 0, r = 100,
  glide = 80, glide_mode = "auto",
}
track("bass", bass)
  :melody("c . c c/  eb . c . g1 . bb1 c/  . c eb f")
  :gain(1.1)
```

Y un lead, en C4, con el ancho de pulso movido por el LFO (`pwm_src =
"lfo"`), un vibrato suave (`lfo_pitch`) y el filtro que sigue al teclado
(`kbd`):

```lua
-- 13-sh101-lead.lua
bpm(124)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . . .  3 . . .  1 . 1 .  3 . . .")
  :gain(0.6)

-- Un lead en C4: sierra y pulso que se ensancha y se estrecha con el LFO,
-- sustain alto, el filtro que sigue al teclado y un vibrato suave. Las
-- notas ligadas (/) deslizan sin volver a atacar.
local lead = sh101{
  root = "C4",
  saw = 0.7, pulse = 0.5, pw = 0.5, pwm_src = "lfo", pwm_amt = 0.5,
  cutoff = 1800, res = 0.35, env_amt = 0.3, kbd = 0.6,
  a = 5, d = 400, s = 0.7, r = 250,
  lfo_rate = 5.5, lfo_pitch = 0.15,
  glide = 120, glide_mode = "auto",
}
track("lead", lead)
  :melody("g _ _ bb/  c5 _ _ _  bb _ g/ f  g _ _ _")
  :gain(1.1)
```

`quality = 2` (por defecto) pasa el filtro al doble de la frecuencia:
pliega menos cuando satura con mucha resonancia, por un 25 % más de CPU
(alrededor de un 1,3 % de un núcleo, frente al 1 % con `quality = 1`).
`hpf` (0 a 3) añade un paso alto fijo tras el filtro y `drift` una deriva
de afinación mínima y lenta, la misma en cada render con la misma semilla.

**Límites.** Es solo monofónico: no tiene `voices` (para acordes, el
`subharm` con `voices` o un instrumento de samples). La envolvente (`a`,
`d`, `s`, `r`), `quality`, `hpf`, `lfo_sync` y los modos (`vca`,
`glide_mode`, `pwm_src`, `lfo_wave`) no admiten `ramp()`, `lfo()` ni
lanes; el corte, la resonancia, los niveles, `pw`, el glide y el LFO, sí
(la tabla de [`sh101`](#sh101-opciones-) dice cuáles).

> **Usado en el tutorial:** [paso 11, Un bajo que no choque con el bombo](PRIMERA-CANCION.md#paso-11-un-bajo-que-no-choque-con-el-bombo).

#### Paso a paso

Una sierra sola, con el filtro medio cerrado y la envolvente que lo abre
en cada nota:

```lua
bpm(124)
track("b", sh101{ cutoff = 400, env_amt = 0.6, s = 0, d = 200 })
  :melody("c . c .  eb . c .  g1 . bb1 .  c . . .")
```

Con la resonancia alta y el corte barriendo dos compases, se oye el
filtro; alterna `quality = 1` y `2` para compararlos:

```lua
bpm(124)
track("b", sh101{
  cutoff = ramp(150, 6000, "2 compases"), res = 0.85, env_amt = 0.3,
  s = 0, d = 200, quality = 2,
})
  :melody("c . c .  eb . c .  g1 . bb1 .  c . . .")
```

El sub en sus tres modos, cada uno en un paso: una octava abajo, dos, y el
pulso estrecho dos octavas abajo:

```lua
bpm(124)
track("b", sh101{ saw = 0.6, cutoff = 900, sub = 0.8 })
  :steps("1{sub_div=2} _ _ _  1{sub_div=4} _ _ _  1{sub_div=4,sub_wave=pulse25} _ _ _  . . . .")
```

Legato y glide en `auto`: solo las notas con `/` deslizan, sin volver a
atacar; las demás atacan otra vez en su altura:

```lua
bpm(124)
track("b", sh101{ glide = 120, glide_mode = "auto", s = 0.5, cutoff = 1200 })
  :melody("c _ _ g/  _ _ c . eb _ f/ _  g _ c/ _")
```

Y el LFO al compás: `lfo_sync = 4` da cuatro ciclos por compás, en fase con
él; `lfo_wave = "random"` cambia el corte a saltos en cada ciclo:

```lua
bpm(124)
track("b", sh101{
  cutoff = 700, res = 0.6, s = 0.6,
  lfo_wave = "random", lfo_sync = 4, lfo_filter = 1.5,
})
  :melody("c _ _ _  _ _ _ _  eb _ _ _  _ _ _ _")
```

### Un bombo sintetizado (kick)

`kick{...}` es un bombo sin sample. Un seno cuya frecuencia cae deprisa
desde `sweep` (Hz) hasta la nota: eso es el golpe; lo que queda, el cuerpo
grave. Encima, un click de ruido filtrado muy corto marca el ataque. Es
monofónico y barato: un golpe nuevo corta el que suena con un fundido de
`choke` ms (sin clic), y cada golpe empieza desde cero en la misma fase,
así que todos los golpes iguales suenan exactamente igual. Suena entero
aunque el paso sea corto (no hace falta `_`).

```lua
-- 29-bombo.lua
bpm(128)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps(". . 2 .  3 . . .  . 6 2 .  7 . . .")
  :gain(0.5)

-- Un bombo a negras: el barrido de 250 Hz a la nota (C1) en 40 ms da el
-- golpe, el click lo marca sobre el break y algo de drive le da cuerpo.
-- El cuarto golpe lleva accent; el penúltimo, más corto y más agudo.
local bd = kick{ root = "C1", sweep = 250, sweep_t = 40, decay = 320, click = 0.3, drive = 0.4 }
track("bombo", bd)
  :steps("x . . .  x . . .  x . . x!  x . x{decay=120,sweep=400} .")
  :gain(0.6)
```

**Qué hace cada parámetro** (la tabla de [`kick`](#kick-opciones-) tiene
todos los rangos):

- **La nota** (`root`, o la del paso: `x^5`, `melody`): la frecuencia final,
  el cuerpo. G1 (49 Hz) por defecto; de C1 a A1 (33 a 55 Hz) para techno y
  breaks, más abajo para un sub kick.
- **El barrido**: `sweep` es dónde empieza (de 150 a 400 Hz da pegada; más
  arriba, un «piuu» de los ochenta; igual a la nota, sin barrido),
  `sweep_t` lo que tarda en llegar a la nota (de 20 a 60 ms; menos, un golpe
  seco; más, se oye bajar) y `sweep_curve` su forma (0, recta; 1, cae casi
  todo al principio: más pegada).
- **El volumen**: sube en 0,3 ms, se sostiene `tail` ms (0 por defecto; de
  50 a 200 para un sub kick largo) y cae 60 dB en `decay` ms (de 150 a 400
  para techno; 1000 o más para un 808). En vivo, soltar la tecla acaba la
  cola.
- **El click**: `click` su nivel (0,2-0,4 en techno; 0,6-1 para que corte
  sobre un break), `click_t` lo que dura (de 1 a 8 ms) y `click_tone` dónde
  suena (2-3 kHz, un «toc»; 5-8 kHz, un «tic»).
- **El tono**: `body` mezcla el seno con una triangular en fase (más
  armónicos impares: se oye en altavoces pequeños); `drive` lo satura
  (0,2-0,5 le da cuerpo; cerca de 1, distorsionado); `cutoff` es un paso
  bajo detrás (abierto por defecto; 3-8 kHz suaviza el click y la
  saturación).
- **La salida**: `level` y `pan`. Detrás de la saturación hay siempre un
  paso alto fijo a 20 Hz que quita la continua (le quita 0,7 dB a un bombo
  de 49 Hz).
- **Cada golpe**: `phase` es dónde empieza la onda (0, el cruce por cero:
  sin clic; 90, el pico: un golpe más seco, con algo de clic), `choke` el
  fundido del golpe que se corta (1,5 ms; más largo, se oye la cola del
  anterior debajo).

**Sonidos de partida.** `preset` da un punto de partida; lo que escribas
además manda sobre él:

| `preset` | Cómo suena | Raíz |
|---|---|---|
| `"techno"` | seco y corto (260 ms), con pegada y algo de `drive` | G1 |
| `"sub"` | largo y grave (1,4 s con 120 ms de cola), casi un seno, sin click | D1 |
| `"break"` | click fuerte (0,85, 4 ms) y cuerpo corto (200 ms), para que corte sobre un break | A1 |
| `"dist"` | saturado (`drive` 0,9) y con cuerpo (`body` 0,4), con el paso bajo a 7 kHz | G1 |

**Por paso**, como en los demás synths, `!` (accent: un 40 % más fuerte),
`/` (el golpe se liga al anterior: la nota se desliza en `glide` ms sin
volver a golpear) y la velocidad (`x@0.5`). Y entre llaves, lo que cambia
ese golpe: `{decay=120}`, `{sweep=400}`, `{sweep_t=20}`, `{tail=50}`,
`{click=1}` y `{cutoff=800}` o `{lp=800}` (su paso bajo). Los demás
efectos por paso (`{crush=6}`, `{lp=800,q=4}`) no valen en un bombo: van
en la pista (`:fx`). Con `{mod=nombre}`, su modulación por golpe (volumen,
pan, pitch y el corte del paso bajo).

**Un bombo y un bajo que cede.** El bajo en las contras, con un sidechain
por patrón (ver [Un bajo que cede con cada bombo](#un-bajo-que-cede-con-cada-bombo-sidechain)):
baja con cada golpe del secuenciador del bombo, sin retraso.

```lua
-- 30-bombo-y-bajo.lua
bpm(126)
track("bombo", kick{ preset = "techno" })
  :steps("x . . .  x . . .  x . . .  x . . .")

-- Un bajo en las contras que además cede con cada golpe del bombo: por
-- patrón (exacto, sin retraso), -9 dB por debajo de 150 Hz, y vuelve en
-- 160 ms, lo que dura el cuerpo del bombo.
track("bajo", sh101{ saw = 0.8, cutoff = 500, res = 0.5, env_amt = 0.4, d = 180, s = 0 })
  :melody(". . c .  . . c .  . . eb .  . . g1 .")
  :sidechain("bombo", { depth = -9, attack = 3, release = 160, band = 150 })
  :gain(0.9)
```

**Aliasing.** La saturación crea armónicos que, por encima de la mitad de
la frecuencia del motor, se pliegan y suenan como zumbidos que no son de la
nota. Con `quality = 2` (por defecto), el oscilador, el click y la
saturación van al doble de la frecuencia y se filtran antes de bajar: con
`drive = 1` en una nota aguda, lo plegado queda a unos -75 dB de la señal
(con `quality = 1`, a unos -37: se puede oír con `drive` alto). `quality =
1` es un 25 % más barato (0,57 % de un núcleo frente a 0,75 % con un golpe
por negra) y sobra con `drive` por debajo de 0,3 o con un paso bajo cerrado.
Con 2, el golpe sale unas 15 muestras (0,3 ms) más tarde.

#### Paso a paso

Un sonido de partida; cambia `"techno"` por `"sub"`, `"break"` o `"dist"`:

```lua
bpm(128)
track("bd", kick{ preset = "techno" }):steps("x . . .  x . . .  x . . .  x . . .")
```

El barrido, cada vez más largo: de 10 a 150 ms y vuelta en cuatro compases
(cada golpe toma el `sweep_t` del momento en que suena):

```lua
bpm(128)
track("bd", kick{ sweep = 300, sweep_t = lfo("4 compases", 10, 150) })
  :steps("x . . .  x . . .  x . . .  x . . .")
```

El decay, de seco a un 808, en cuatro compases (se mueve también dentro de
cada golpe):

```lua
bpm(128)
track("bd", kick{ sweep = 200, decay = ramp(80, 1500, "4 compases") })
  :steps("x . . .  . . . .  x . . .  . . . .")
```

El click sobre un break: súbelo hasta que el bombo se oiga entre la caja y
los platos sin subir el volumen:

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps(". . 2 .  3 . 4 .  . 6 2 .  7 . 8 .")
track("bd", kick{ preset = "break", click = 1, click_tone = 2500 })
  :steps("x . . .  . . . .  . . x .  . . . .")
```

La saturación al máximo; alterna `quality = 1` y `2` y escucha si aparece
un zumbido por encima de la nota:

```lua
bpm(128)
track("bd", kick{ preset = "dist", drive = 1, quality = 1 })
  :steps("x . . .  x . . .  x . . .  x . . .")
```

Redisparos rápidos (`r4`, `r2`): cada golpe corta al anterior con el
fundido de `choke`, sin clics:

```lua
bpm(128)
track("bd", kick{ preset = "techno" }):steps("x . . .  xr4 . . .  x . . .  x . xr2 .")
```

**Límites.** Es solo monofónico: un golpe a la vez (sin acordes). `phase`,
`choke` y `quality` se fijan con el bombo al cargar (no admiten `ramp()`,
`lfo()` ni lanes); `sweep_t`, `sweep_curve`, `tail` y `click_t` los toma
cada golpe al nacer (con una curva, el valor del momento del golpe); los
demás se mueven también dentro de un golpe. El paso alto contra la continua
es fijo. Un `drive` alto con `quality = 1` pliega (ver arriba).

### Síntesis FM (fm)

`fm{...}` hace timbres que los synths de filtro no dan: campanas,
marimbas, piano eléctrico, bajos metálicos, platos. Cada **operador** es un
seno. Unos suenan (las **portadoras**) y otros no se oyen: mueven la fase de
otro (los **moduladores**). Lo que se oye depende de dos cosas:

- **El `ratio` del modulador** (su frecuencia frente a la de la nota). Un
  ratio **entero** (1, 2, 3, 14) da un sonido **armónico**, con altura clara:
  piano eléctrico, órgano, bajo. Un ratio **con decimales** (3,5, 1,41,
  2,7) da parciales que no son armónicos de la nota: **inarmónico**,
  campanas, metales, gongs.
- **Su `nivel`**, que en un modulador es el **índice de modulación**: con
  poco, casi un seno; con mucho, brillante y lleno de armónicos. Su
  envolvente (`a`, `d`, `s`, `r`) cambia el brillo dentro de cada nota: un
  modulador que cae deprisa da el «golpe que se suaviza» del piano
  eléctrico.

En una portadora, `nivel` es su volumen y su envolvente la del sonido. El
operador de número más alto tiene **realimentación** (`fb`): se modula a sí
mismo; hasta 0,3 calienta, hacia 0,6 se acerca a una sierra y cerca de 1
suena a ruido. Cómo se conectan los operadores lo dice `algoritmo` (los
dibujos, en [`fm`](#fm-opciones-)).

**Un piano eléctrico:**

```lua
-- 34-fm-piano.lua
bpm(92)
-- Un piano eléctrico con dos operadores: la portadora (el 1) suena y el
-- modulador (el 2, en 1:1) le da el brillo. La envolvente del modulador
-- cae deprisa (d = 600, s = 0.1): cada nota empieza con un golpe brillante
-- que se suaviza. Con vel2 = 0.9, tocar fuerte brilla más.
local piano = fm{
  ops = {
    { ratio = 1, nivel = 1, a = 1, d = 1800, s = 0.25, r = 400, vel = 0.8, tecla = 0.2 },
    { ratio = 1, nivel = 0.35, a = 1, d = 600, s = 0.1, r = 400, vel = 0.9, tecla = 0.5 },
  },
  fb = 0.1,
}
track("piano", piano)
  :melody("c3+eb3+g3 _ _ _  . . bb2+d3+f3@0.6 _  _ _ . .  ab2+c3+eb3 _ _ _")
  :gain(0.45)
```

**Una campana**, y la misma con un ratio entero, para oír la diferencia:

```lua
-- 35-fm-campana.lua
bpm(100)
-- Una campana: el modulador en un ratio con decimales (3,5) da parciales
-- que no son armónicos de la nota, y se apaga más despacio que el golpe.
-- Debajo, el mismo sonido de partida con el modulador en 2 (entero):
-- suena armónico, más a órgano que a campana.
track("campana", fm{ preset = "campana" })
  :melody("c5 . . .  g4 . . .  eb5 . . .  . . . .")
  :gain(0.7)
track("armonica", fm{ preset = "campana", ratio2 = 2 })
  :melody(". . . .  . . . .  . . . .  c4 . . .")
  :gain(0.6)
```

**Los operadores** van en `ops`, del 1 en adelante, con `ratio`, `fino`
(cents: unos pocos dan un batido lento), `fijo` (Hz que no siguen la nota:
percusión metálica), `nivel`, `a`, `d`, `s`, `r` (ms), `vel` (cuánto sigue el
nivel a la velocidad: en un modulador, más brillo al tocar fuerte) y
`tecla` (con 1, la mitad de nivel por octava por encima de C4: las notas
agudas, menos brillantes). Todos están también planos (`ratio2`, `nivel2`,
`d2`...): así se cambia uno sin escribir la tabla, y así se automatizan
`nivel` y `fino` (`nivel2 = ramp(0, 1, "4 compases")`, lanes, macros, mandos).

**Un bajo metálico**, mono y ligado, con el índice moviéndose:

```lua
-- 36-fm-bajo.lua
bpm(124)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . . .  3 . . .  1 . 1 .  3 . . .")
  :gain(0.5)

-- Un bajo FM metálico: mono con legato (las notas con / se deslizan), el
-- modulador en 1:1 con realimentación y un índice que cae en cada nota.
-- El índice sube a lo largo de dos compases: de redondo a metálico.
track("bajo", fm{ preset = "bajo", nivel2 = ramp(0.2, 0.7, "2 compases") })
  :melody("c . c c/  eb . c . g1 . bb1 c/  . c eb f")
  :gain(0.6)
```

**Sonidos de partida.** `preset` parte de uno; lo demás de la tabla manda
sobre él: `fm{ preset = "campana", ratio2 = 2 }`.

| `preset` | Cómo suena |
|---|---|
| `"piano_e"` | piano eléctrico: un golpe brillante que se suaviza y más brillo al tocar fuerte |
| `"campana"` | campana: un modulador inarmónico (3,5) que se apaga despacio, cola larga |
| `"metal"` | un charles: dos operadores con frecuencias fijas (no siguen la nota), índice alto y realimentación |
| `"marimba"` | marimba: un golpe de maza muy corto (el modulador en 4) sobre un tono que cae en medio segundo |
| `"bajo"` | bajo FM metálico: mono con legato, 1:1 con realimentación y un índice que cae |
| `"pad"` | un pad que se abre despacio: dos pares, los índices subiendo en dos o tres segundos, un par desafinado y vibrato que llega tarde |

**Notas y voces.** Es polifónico: 8 voces (`voices`), y con todas
ocupadas la nueva se lleva la más antigua. Toca acordes (`c3+eb3+g3` en
`melody`), `arp()`, la velocidad (`@0.5`), `!` (un 40 % más fuerte) y `/`
(ligada: con `voices = 1` y `glide`, se desliza). `vib_hz`, `vib_prof` y
`vib_ret` dan un vibrato que llega poco a poco; `cutoff`, un paso bajo a la
salida; y por nota, su paso bajo: `{lp=800}` en `steps` o `{cutoff=800}`
(en `steps` y en `melody`).

#### Paso a paso

El índice de modulación, de un seno a brillante en cuatro compases:

```lua
bpm(100)
track("f", fm{ ops = { { s = 1 }, { s = 1 } }, nivel2 = ramp(0, 1, "4 compases") })
  :melody("c3 _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
```

Ratios enteros y con decimales: cambia `ratio2 = 2` por `3.5` o `1.41`:

```lua
bpm(100)
track("f", fm{ ops = { { d = 2000, s = 0 }, { ratio = 2, nivel = 0.4, d = 1500, s = 0 } } })
  :melody("c4 . . .  g3 . . .  c4 . . .  eb4 . . .")
```

Cuatro operadores: con `algoritmo = 5` (dos pares), un par hace el cuerpo
y el otro un tintineo agudo (ratio 14) que se apaga deprisa; cambia a `4`
(tres a uno) o `7` (aditivo) para oír otras conexiones:

```lua
bpm(96)
track("f", fm{ algoritmo = 5, ops = {
  { ratio = 1, nivel = 1, d = 1500, s = 0.3 },
  { ratio = 1, nivel = 0.25, d = 500, s = 0.1 },
  { ratio = 1, nivel = 0.3, d = 400, s = 0 },
  { ratio = 14, nivel = 0.2, d = 120, s = 0 },
} }):melody("c3 _ _ _  eb3 _ _ _  g3 _ _ _  bb3 _ _ _")
```

La realimentación, de 0 a 1:

```lua
bpm(100)
track("f", fm{ ops = { { s = 1 }, { s = 1, nivel = 0.2 } }, fb = ramp(0, 1, "4 compases") })
  :melody("c3 _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
```

**Aliasing y `quality`.** Con índices altos (y con realimentación) el FM
crea armónicos por encima de lo que se puede representar, que se pliegan
y suenan como tonos que no son de la nota (un «zumbido» metálico que no
sigue la melodía). Con `quality = 2` (por defecto), los operadores van al
doble de la frecuencia de muestreo y lo plegado baja mucho: en una nota
aguda con el modulador en 3, de -42 a -74 dB con `nivel2 = 0.5` y de -7 a
-44 dB con el índice al máximo. `quality = 1` cuesta un 35-40 % menos y
basta con índices bajos o notas graves. Con la realimentación cerca de 1 ya
es casi ruido, y ahí el doble ayuda poco.

**Límites.** El índice máximo son 8 radianes (`nivel = 1` en un modulador)
y la realimentación 1,6 radianes (`fb = 1`): más allá todo es ruido. Un
operador que pasaría de la mitad de la frecuencia de muestreo (un ratio
alto sobre una nota aguda) se va apagando y se calla: no se pliega, pero
esa nota pierde lo que ese operador ponía. Cuatro operadores y siete
algoritmos (no los 32 de seis operadores de un DX7). Cada voz con cuatro
operadores y `quality = 2` cuesta un 1,35 % de un núcleo (medido en
x86_64): ocho voces, un 11 %. La envolvente de cada operador, su `ratio`, `fijo`,
`vel` y `tecla` se fijan al cargar; se mueven en el tiempo su `nivel` y su
`fino`, `fb`, `cutoff`, `level`, `pan`, `glide` y el vibrato. Por nota, solo
su paso bajo (`{cutoff=800}`; en `steps`, también `{lp=800}`).

### Percusión sintética: caja, charles, palmas y tom

`snare{...}` (caja), `hat{...}` (charles), `clap{...}` (palmas) y
`tom{...}` son percusión sin samples, para breakcore e IDM. Como el bombo:
monofónicos (un golpe nuevo corta el que suena con un fundido de `choke`
ms, sin clic), baratos, y cada golpe empieza desde cero, así que dos golpes
iguales suenan exactamente igual. Para que no suenen a máquina, `variacion`
(de 0 a 1) cambia un poco cada golpe (tono, decay, nivel, el ruido y sus
filtros), siempre igual en cada ejecución: cambia `seed` para otra
secuencia. Todos admiten `!` (accent), `@` (velocidad), `^n` (la nota) y
`rN`, y entre llaves lo que cambia de su golpe.

**Breakcore: caja seca y charles con redobles.**

```lua
-- 37-caja-y-charles.lua
bpm(172)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 1 2  . 1 3 .  2 . 6 .")
  :gain(0.45)

-- Caja seca de breakcore: el chasquido cae en 60 ms y algo de drive. El
-- último paso es un redoble de 8 que crece de 0,3 a 1 y sube 5 semitonos.
local sd = snare{ preset = "breakcore", snap_decay = 60, drive = 0.3 }
track("caja", sd)
  :steps(". . . .  x . . .  . . . .  x . . xr8{vol=0.3..1,pitch=0..5}")
  :gain(0.7)

-- Charles metálico: cerrados con dos abiertos ({open}) que corta el
-- siguiente cerrado, y un redoble de 4 cuyo decay se alarga.
local hh = hat{ preset = "metal", decay = 30, decay_abierto = 350 }
track("charles", hh)
  :steps("x x x{open} x  x x x x  x x x{open} x  xr4{decay=10..80} x x x")
  :gain(0.5)
```

**IDM: cada golpe distinto.**

```lua
-- 38-percusion-idm.lua
bpm(140)

-- Caja IDM: mucha caída de pitch y cada golpe distinto por paso (más
-- chasquido, más corto, más grave); variacion la mueve un poco en cada
-- golpe, siempre igual en cada ejecución (seed).
local sd = snare{ preset = "idm", variacion = 0.3, seed = 7 }
track("caja", sd)
  :steps(". . . .  x . . x{snap=1,snap_decay=30}  . x{caida=24,caida_t=60} . .  x^-3 . xr3{cuerpo_decay=20..200} .")
  :gain(0.5)

-- Charles de ruido corto, con el metal subiendo en una curva y un golpe
-- abierto y brillante.
local hh = hat{ preset = "glitch", metal = ramp(0.7, 2, "2 compases") }
track("charles", hh)
  :steps("x . x x  . x{hp=9000} x .  x x . x{open,decay_abierto=150}  xr16{vol=0.1..0.8} . . .")
  :gain(0.45)

-- Palmas y un tom que recorre la escala.
track("palmas", clap{ preset = "seca" }):steps(". . . .  . . . .  . . . .  x . . ."):gain(0.6)
track("toms", tom{ preset = "medio" })
  :steps(". . . .  . . . .  . . x^7 .  x^3 . x x^-5")
  :gain(0.45)
```

**La caja** (`snare`; la tabla de [`snare`](#snare-opciones-) tiene los
rangos). Tiene dos partes que `ruido` reparte (0, solo cuerpo; 1, solo
ruido; 0,6 por defecto):

- **El cuerpo**: dos senos, en la nota (`root`, F#3, o la del paso) y a
  `ratio` veces (1,5 por defecto) con `cuerpo2` de nivel; `cuerpo` lo sube
  o lo baja y `cuerpo_decay` es lo que dura (de 60 a 200 ms, más largo
  suena a tom). `caida` (semitonos) y `caida_t` (ms) hacen que empiece más
  agudo y baje: 3 a 7 semitonos en 20 ms dan pegada; 12 a 24 en 50 a 100
  ms, el «piu» de la caja IDM.
- **El chasquido**: ruido por un paso alto (`snap_tipo = "hp"`, por
  defecto; más aire) o un paso banda (`"bp"`; más «tsss» con color) en
  `snap_filtro` Hz (de 1500 a 5000) con `snap_q` (resonancia, de 0 a 1),
  a nivel `snap`. `snap_decay` es lo que más cambia el carácter: 30 a 80 ms
  es una caja seca de breakcore, 150 a 400 una caja larga de ruido.
  `tono_ruido` lo oscurece (-1) o lo abrillanta (1).
- **Después**: `drive` (saturación: de 0,3 a 0,6 la endurece, 1 la rompe),
  `cutoff` (paso bajo), `level`, `pan`.

**El charles** (`hat`; la tabla de [`hat`](#hat-opciones-)):

- **La fuente**: `fuente = "metal"` (seis cuadradas a frecuencias sin
  relación armónica: el sonido metálico de las cajas de ritmos), `"ruido"`
  (más suave y «sss») o `"mezcla"`. `metal` (0,25 a 4) las sube y mueve los
  filtros con ellas: por debajo de 1, más sucio y grave; por encima, más
  fino y agudo. La nota (`root`, C4, o `x^n`) también las mueve.
- **Los filtros**: un paso alto de 24 dB/oct en `hp` Hz (de 5000 a 9000;
  más bajo, más cuerpo y más basto) y un paso banda en `bp` Hz con `q`;
  `brillo` mezcla el paso alto (1) con el paso banda (0, más apagado y con
  tono).
- **El golpe**: `ataque` (ms; 0,1 por defecto, más es un «chh» suave),
  `decay` (cerrado: de 15 a 60 ms) y `decay_abierto` (con `{open}` en el
  paso: de 200 a 800 ms). `curva` lo hace más recto y cortado (1) en vez
  de caer exponencial (0). Un golpe cerrado corta el abierto que suena,
  como en un charles de verdad. Entre pistas (un abierto en otra pista),
  `pista:choke(n)` en las dos.
- **Después**: `drive`, `cutoff`, `level`, `pan`; para reducir bits, el
  `crush` de la pista (`:fx("crush", { bits = 6 })`).

**Las palmas** (`clap`): `rafagas` golpes de ruido (de 1 a 8; 3 o 4 suenan
a palmas, 1 a un golpe de ruido) separados `separacion` ms (de 5 a 15) y una
cola de `decay` ms, todo por un paso banda en `bp` Hz (de 800 a 2000) con
`q`. **El tom** es el bombo con otros valores de partida: los mismos
parámetros que [`kick`](#kick-opciones-) y la nota en `root` (A2) o en el
paso (`x^7`).

**Sonidos de partida** (`preset = "..."`; lo demás de la tabla manda sobre
él):

| Instrumento | Sonidos |
|---|---|
| `snare` | `breakcore` (seca y corta), `idm` (caída de pitch grande), `larga` (ruido largo y brillante), `dist` (saturada) |
| `hat` | `metal` (cerrado metálico), `glitch` (ruido muy corto), `abierto` (largo), `brillante` (agudo y saturado) |
| `clap` | `clasica`, `seca`, `sala` (cola larga), `dist` |
| `tom` | `grave`, `medio`, `agudo`, `electro` (barrido largo) |

**Por paso**, entre llaves, lo que cambia ese golpe: en la caja `snap`,
`snap_decay`, `snap_filtro`, `snap_q`, `caida`, `caida_t`, `cuerpo`,
`cuerpo_decay`, `ratio`, `cuerpo2`, `ruido`, `tono_ruido`; en el charles
`open` (`x{open}`, `x{open,decay_abierto=200}`), `decay`, `decay_abierto`,
`metal`, `hp`, `bp`, `q`, `brillo`, `ataque`, `curva`, `tono_ruido`; en las
palmas `rafagas`, `separacion`, `decay`, `bp`, `q`, `tono_ruido`; en todos,
`{lp=...}` (su paso bajo). Y los redobles con rampa (`xr8{vol=0.3..1}`,
ver la sección 3).

**Aliasing y rangos recomendados.** Con `quality = 2` (por defecto) todo
va al doble y se diezma: el charles deja lo plegado unos 20 dB más abajo
que con `quality = 1`, que cuesta un 30 a 50 % menos. Lo que más pliega:
`drive` alto en el charles (por encima de 0,5, mejor con `quality = 2`),
`metal` por encima de 2 con notas altas (las cuadradas se apagan solas
cerca del límite, así que suben menos de lo que se pide) y `hp` o
`snap_filtro` por encima de 14 kHz. Cada pista cuesta como mucho un 1,6 %
de un núcleo (un charles a fusas con `quality = 2`).

**Límites.** Monofónicos: un golpe a la vez. `choke`, `quality`,
`variacion`, `fuente` y `snap_tipo` se fijan al cargar; lo demás admite
`ramp()`, `lfo()`, lanes, macros y mandos MIDI, también dentro de un golpe
(`rafagas`, `separacion`, `ataque` y `curva` los toma el golpe al
empezar). No hay `choke = "nombre"` en el instrumento: entre pistas,
`pista:choke(n)`. La percusión metálica (cencerro, platillo) no tiene
instrumento propio: un charles con `metal` bajo, `decay_abierto` largo y
`hp` bajo da platillos; un `fm` con operadores fijos, cencerros.

### Arpegios (arp)

`arp(notas, opciones)` convierte unas notas en un patrón para `melody`.
Se calcula al cargar el script y sin azar: la misma llamada da siempre las
mismas notas, y `tostring(arp(...))` te dice cuáles (es el texto que
escribirías a mano: `"c3 d#3 g3 c3 ..."`). Vale en cualquier pista con
notas: los synths (`sh101`, `sub`, `subharm`, `acid`), un instrumento de
samples y una pista de cortes. La tabla de modos y la de opciones están en
[`arp`](#arpnotas--opciones).

**Un acorde menor en un sh101**, ligado para que el glide en `auto` lo
deslice:

```lua
-- 31-arp-sh101.lua
bpm(124)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . . .  3 . . .  1 . 1 .  3 . . .")
  :gain(0.5)

-- Do menor en un sh101: sube y baja por dos octavas en semicorcheas,
-- ligado (gate = "legato"): con glide_mode = "auto", cada nota se desliza
-- hasta la siguiente. Una de cada tres, más fuerte (las otras, a 0,6), y
-- algo de swing en las pares.
local bass = sh101{
  saw = 0.8, cutoff = 700, res = 0.6, env_amt = 0.4, s = 0.5,
  glide = 40, glide_mode = "auto",
}
track("arp", bass)
  :melody(arp("c2 eb2 g2", {
    modo = "sube_baja_sin", oct = 2, div = "1/16", gate = "legato",
    acento = "x . .", acento_vol = 0.6, swing = 56,
  }))
  :gain(0.9)
```

**El mismo acorde, con cuatro notas, en un subharm**, de los extremos al
centro y con un hueco:

```lua
-- 32-arp-subharm.lua
bpm(110)
local sh = subharm{
  o1 = { div = 1, rdiv = 4, pan = -0.4 },
  s1 = { div = 2, rdiv = 3, pan = 0.4, level = 0.6 },
  cutoff = 1400, res = 0.4,
}
-- Un acorde de cuatro notas, de los extremos al centro, en corcheas que
-- suenan la mitad de su tiempo; la cuarta de cada cuatro, en silencio.
track("sh", sh)
  :melody(arp("c3 eb3 g3 bb3", {
    modo = "converge", div = "1/8", gate = 0.5, silencios = "x x x .",
  }))
```

**Un corte tocado como arpegio.** En una pista de cortes, C4 es el corte
tal cual; las demás notas lo suben o lo bajan:

```lua
-- 33-arp-corte.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . . .  . . 1 .  . . . .  . . . ."):gain(0.5)

-- Un corte tocado como arpegio: en una pista de cortes, C4 es el corte 1
-- tal cual. Aquí, la caja del break; con un sample de voz, una sílaba.
-- En los cortes no hay !: el acento es de volumen (acento_vol).
track("voz", amen:slice_at(3))
  :melody(arp("c4 eb4 g4 bb4", {
    modo = "diverge", div = "1/16", acento = "x . . .", acento_vol = 0.5,
  }))
  :gain(0.45)
```

**Cómo se reparte en el tiempo.** Cada nota ocupa `div` pasos de la rejilla
(siempre de semicorcheas): `"1/16"` uno, `"1/8"` dos, `"3/16"` tres,
`"1/4"` cuatro. Lo que no cae en la rejilla (los tresillos, `"1/12"`) es un
error que te dice la figura más cercana que sí cae. `gate` es la parte de
esos pasos que suena, redondeada a pasos enteros (con `"1/8"` y `gate =
0.5`, un paso de cada dos); con `"1/16"` no hay nada más corto que un paso,
así que para notas más cortas, el decay del instrumento. `gate = "legato"`
alarga cada nota hasta la siguiente y la liga con `/`. El patrón tiene los
pasos de la pista (`largo` para otro número; si no coincide con la pista,
error); el arpegio se repite hasta llenarlos.

**Ritmo y dinámica.** `swing` retrasa las notas pares como `pista:swing`
(con semicorcheas, es exactamente lo mismo). `acento = "x . . x"` y
`silencios = "x x . x"` van por posición de nota y se repiten; un silencio
gasta su nota. El acento es `!` en los synths (el acid lo nota más; el
`sh101` no tiene accent: usa `acento_vol`), o, con `acento_vol`, el volumen
de las notas sin acento (vale en todas las pistas). `por_paso = { "", "@0.5" }`
pone un sufijo de `melody` a cada nota, por posición.

#### Paso a paso

Los modos con el mismo acorde: cambia `"sube"` por `"baja"`, `"sube_baja"`,
`"converge"`... (la tabla está en [`arp`](#arpnotas--opciones)):

```lua
bpm(124)
track("a", synth("acid", { cutoff = 600, res = 0.6 }))
  :melody(arp("c3 eb3 g3", { modo = "sube", oct = 2 }))
```

En corcheas y con la mitad de gate; luego prueba `gate = "legato"`:

```lua
bpm(124)
track("a", synth("acid", { cutoff = 600, res = 0.6 }))
  :melody(arp("c3 eb3 g3 bb3", { modo = "sube_baja_sin", div = "1/8", gate = 0.5 }))
```

Swing y acentos (en el acid, el acento abre el filtro):

```lua
bpm(124)
track("a", synth("acid", { cutoff = 500, res = 0.7, envmod = 0.6 }))
  :melody(arp("c3 eb3 g3", { oct = 2, swing = 62, acento = "x . . x . ." }))
```

El mismo arpegio en un sub (una octava abajo) y en un subharm:

```lua
bpm(110)
local a = arp("c2 eb2 g2", { modo = "sube_baja", div = "1/8" })
track("sub", synth("sub", { tone = 300 })):melody(a)
track("sh", subharm{ o1 = { div = 1, rdiv = 4 }, cutoff = 1200 }):melody(a)
```

Al azar, pero siempre el mismo con la misma semilla (sin `semilla`, error):

```lua
bpm(124)
track("a", synth("acid")):melody(arp("c3 d3 eb3 g3 bb3", { modo = "azar", semilla = 7 }))
```

**Límites.** La rejilla es de semicorcheas: sin tresillos y sin notas más
cortas que un paso. Las notas llevan su octava (el arpegio no sabe la raíz
de la pista); no hay acordes por nombre (`"Cm7"`) ni grados de `key()` en la
entrada. Una nota que pasa de MIDI 127 con `oct` es un error, y una que se
aleja más de ±36 semitonos de la raíz del instrumento, el error de
`melody`. Los efectos por paso de los cortes (`{lp=800}`) no valen en
`melody`, y por eso tampoco en `por_paso`. Lo que genera no está escrito en
el código: el resaltado en vivo no lo marca y el piano roll no lo edita.
Las opciones no admiten `ramp()` ni `lfo()` (se calcula al cargar). No hay
arpegiador en vivo por MIDI (ver «Ideas»).

### Tocar con expresión por nota (MPE)

Con un controlador MPE (el Roli Seaboard, por ejemplo) y `mpe = true` en
`[midi]` (ver «MIDI» en la sección 2), un sintetizador polifónico con
`:mpe{}` da a cada dedo su bend, su presión y su slide. Las notas del
patrón no tienen expresión: suenan como sin `:mpe`. Selecciona la pista
«pad» y toca:

```lua
-- 14-mpe.lua
bpm(96)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . . .  3 . . .  . . 1 .  3 . . .")
  :gain(0.5)

-- Un pad de subarmónicos de seis voces para tocar con un controlador
-- MPE: cada dedo dobla su nota, la presión le da volumen y abre su
-- filtro, y deslizar hacia arriba le sube la resonancia.
local pad = subharm{
  voices = 6, root = "C3",
  o1 = { div = 1, level = 0.7 },
  s1 = { div = 2, level = 0.5 },
  cutoff = 350, res = 0.3, envmod = 0.2, attack = 40, decay = 900,
}
track("pad", pad)
  :mpe{
    bend = "pitch",
    pressure = { "cutoff", range = 3, curve = 1.5 },
    slide = { "res", range = 0.4 },
  }
  -- Un acorde largo del patrón, sin expresión, para tocar encima.
  :melody("c+eb+g _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
  :gain(0.7)
```

Con `pressure = { "gain", range = 1 }` la nota solo suena mientras se
aprieta (como un instrumento de viento); con `range = 0.5`, la presión
añade la otra mitad del volumen. En un `sh101` (mono), la expresión es la
de la nota que suena.

**A medias.** La expresión por nota está hecha y probada con mensajes
MIDI sintéticos, pero aún no con un Seaboard de verdad: puede que su
rango de bend o sus canales pidan ajustes en `[midi]`.

### Una caja más grave que dura lo mismo

`%` transpone sin cambiar la duración: la caja una octava abajo sigue
ocupando su paso (con `^-12` duraría el doble y se comería el golpe
siguiente). En el tracker sale `03%-12`. Con `:formant(0)`, además, su
cuerpo no cambia: suena más grave pero sigue siendo la misma caja (el
panel de efectos dice `· formant 0`).

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 3 .  . . 3%-12 .  1 1 3 .  . . 3%-5 3%7")
  :formant(0)
```

### Texturas con granos y congelar

`:grains()` hace que cada golpe de la pista se deshaga en granos durante su
paso y sus `_`; `:freeze(pos)` congela un instante del corte y lo sostiene.
El panel de efectos lo resume (`⁘ 60 ms · ∿`, `❄ 0.4 · 120 ms · 25/s`).
Todo lo que sea número admite `ramp()` y `lfo()`; el azar (`jitter`,
`spread`) sale de la semilla, así que cada render suena igual.

```lua
bpm(90)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")

-- La cola de la caja, congelada y una octava abajo, dos compases.
track("hielo", amen)
  :length(32)
  :steps("3 _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _  _ _ _ _")
  :freeze(lfo("2 compases", 0.2, 0.6), { size = 120, density = 25, jitter = 15, pitch = -12 })
  :gain(0.5)

-- Un bombo que se deshace: granos cortos cada vez más densos.
track("polvo", amen)
  :steps("1 _ _ _  _ _ _ _  . . . .  . . . .")
  :grains({ size = 30, density = ramp(5, 120, "1 compás"), jitter = 40, spread = 2, seed = 7 })
  :gain(0.4)
```

### Reverse en el último paso del compás

El golpe del último paso va al revés y "aspira" hacia el compás siguiente.

```lua
-- 06-reverse-final.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 7'")
```

### Break reordenado

Los mismos golpes en otro orden: la base del jungle. Cambia los números y
guarda para oír cada versión en el compás siguiente.

```lua
-- 07-break-reordenado.lua
bpm(172)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 4 .  7 . 2 3  . 5 6 .  3 . 8 7")
  :every(2, function(c) c:steps("5 . 1 .  3 . 2 .  1 6 7 .  3 4 3 8") end)
```

### Pegar la batería con un grupo

Un compresor en cada pista reacciona a cada una por separado; en un grupo,
reacciona a la suma: cuando entra el bombo, baja también la caja y los
charles, y la batería suena como un bloque. Los envíos de cada pista
siguen saliendo de ella; el del grupo manda la suma.

```lua
-- 15-grupo-bateria.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("kick", amen:slice_at(1)):steps("x . . .  . . x .  . . . .  . x . .")
track("caja", amen:slice_at(3)):steps(". . . .  x . . .  . . . .  x . . x")
track("hats", amen:slice_at(6)):steps("x x x x  x x x x  x x x x  x x x x"):gain(0.4)
group("bateria", { "kick", "caja", "hats" })
  :fx("compressor", { threshold = -22, ratio = 4, attack = 10, makeup = 4 })
  :fx("distortion", { drive = 2, mix = 0.3 })
  :send("reverb", 0.1)
```

Límites: 4 grupos de un nivel (un grupo no va a otro) y cada pista en un
grupo como mucho. Los envíos de cada pista salen de ella, sin pasar por la
cadena del grupo. Los grupos son de toda la canción: no cambian por
sección.

### Ver lo que suena

Visualizaciones al estilo de Strudel, de una pista o del master, en un
panel arriba del sample y el tracker (o junto a su línea del código, con
`inline = true`).

**1. El espectro del master.** `master():spectrum{ bands = 48 }`: barras
en escala logarítmica de 30 Hz a 20 kHz, que suben de golpe y bajan
despacio para que no parpadeen. Con un barrido de filtro se ve moverse el
corte.

```lua
-- 24-viz-espectro.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
-- Un barrido del filtro de 4 compases, y el espectro del master para
-- verlo subir y bajar.
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("lowpass", { cutoff = 3000, q = 3 })
  :auto("cutoff", { {0, 200, "exp"}, {2, 12000, "exp"}, {4, 200} }, { len = 4 })
master():spectrum{ size = 8, bands = 48 }
```

**2. La forma de onda.** `pista:scope{ size = 6 }` dibuja con Braille lo
que sale de la pista, empezando en un cruce por cero: una nota estable se
queda quieta. `pista:pitchwheel()` dice qué notas suenan, en una rueda
con do arriba; `pista:spiral()` enrolla la onda con el periodo de la nota.

```lua
-- 25-viz-scope-bajo.lua
bpm(120)
-- La forma de onda del bajo: el disparo la deja quieta en cada nota.
track("bajo", sh101{ saw = 1, cutoff = 900, res = 0.4 })
  :melody("c2 _ . c2  eb2 _ g1 .  c2 _ . bb1  . g1 c2 .")
  :scope{ size = 6 }
  :pitchwheel{ size = 6 }
```

**3. El patrón.** `pista:punchcard()` es una rejilla con los golpes de la
pista por paso y el cursor de lo que suena (lo que sonará, con `every`,
`chance` y `fill` ya resueltos); `pista:pianoroll()`, lo mismo con cada
nota del rango y su nombre. Y `inline = true` pone una junto a su línea
del código.

```lua
-- 26-viz-punchcard.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :every(4, function(c) c:reverse() end)
  -- Los golpes de la batería, con el cursor (y lo que cambia cada 4
  -- compases); y un scope pequeño junto a esta línea.
  :punchcard{ size = 8 }
  :scope{ size = 2, inline = true }
```

Cada una entra al cargar (si el script falla, siguen las de antes);
`pista:viz_off()`, `master():viz_off()` y `viz_off()` las quitan. Las de
audio solo hacen trabajar al motor mientras se ven: copia las muestras
de esa pista a una cola; el cálculo y el dibujo, en la interfaz. Con el
editor en su ventana, también salen allí. Si la terminal no pinta Braille
ni bloques, `[interfaz] ascii = true` (o un `LANG` sin UTF-8) las dibuja
con ASCII; `[interfaz] refresco` dice cuántos cuadros por segundo.

Límites: `size` va de 1 a 40 filas y `bands` de 4 a 128; `punchcard` y
`pianoroll` salen del patrón, así que el master no las tiene. Las de audio
ven las 8 pistas del motor y el master; si la interfaz se atrasa, la cola
de cada una (unos 0,34 s) se llena y descarta muestras: se ve a saltos,
pero el audio no cambia.

### Automatizar con lanes

Una lane es una curva de puntos que lleva un parámetro a lo largo de la
pista, como la envolvente dibujada de un DAW, con su propia duración.

**1. Un barrido que no coincide con el patrón.** `pista:auto(parámetro,
puntos, opciones)`: cada punto es `{posición en compases, valor [,
curva]}`, y la curva (`"linear"`, `"exp"`, `"smooth"`, `"step"`) dice cómo
va hacia el siguiente. Para frecuencias, `"exp"`. La lane dura `len`, sea
cual sea el patrón.

```lua
-- 21-lane-barrido.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
-- Un patrón de 3 compases y un barrido de 4 que se repite: cada vuelta
-- del barrido cae en otro sitio del patrón (polirritmo de automatización).
track("drums", amen)
  :length(48)
  :steps(string.rep("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .  ", 3))
  :fx("lowpass", { cutoff = 3000, q = 2 })
  :auto("cutoff", { {0, 200, "exp"}, {3, 9000, "exp"}, {4, 200} }, { len = "4 compases" })
```

**2. Pan suave y saltos sin clics.** Una lane vale en cualquier parámetro
que admita curvas: los de los efectos (`"cutoff"`, o `"highpass.cutoff"`
y `"2.cutoff"` para elegir efecto), `"gain"`, `"pan"`, `"send.reverb"`,
`"pitch"`, los del sintetizador y los de la forma de los cortes. Un
nombre de varios sitios va al primero y lo avisa. Los saltos (`"step"`)
se suavizan en 5 ms.

```lua
-- 22-lane-pan-y-saltos.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  -- El pan va y viene, suave, en 2 compases.
  :auto("pan", { {0, -0.7, "smooth"}, {1, 0.7, "smooth"}, {2, -0.7} }, { len = 2 })
  -- El volumen salta cada negra: el suavizado de 5 ms evita los clics.
  :auto("gain", { {0, 0.3, "step"}, {0.25, 1, "step"}, {0.5, 0.5, "step"}, {0.75, 1, "step"} }, { len = 1 })
```

**3. Una vez, o hasta quedarse.** `mode = "once"` pasa una vez (desde
`offset`) y luego el parámetro vuelve a su valor fijo; `"hold"` se queda
en el último. Con `range = {mín, máx}` los valores van de 0 a 1, y con
`scale = "log"` en escala logarítmica.

```lua
-- 23-lane-una-vez.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("highpass", { cutoff = 40 })
  -- Una subida que pasa una vez a los 4 compases y vuelve a 40 Hz.
  :auto("cutoff", { {0, 0}, {2, 1, "exp"} }, { len = 2, offset = 4, mode = "once", range = {40, 2000}, scale = "log" })
  -- El bend de cada golpe baja de 0 a -12 a lo largo de 8 compases y se queda ahí.
  :auto("bend", { {0, 0}, {8, -12} }, { len = 8, mode = "hold" })
```

**4. Verla y dibujarla.** La pestaña «6 lanes» (F1 «Lanes de
automatización» o Alt-6, que además elige el primer punto) enseña las de la
pista seleccionada, con su curva, el cursor y lo que vale ahora. Con el
ratón: clic en un hueco añade un punto, arrastrar uno lo mueve y clic
derecho lo borra; con un punto elegido, `c` cambia su curva, Supr lo
borra, las flechas lo afinan y Esc lo suelta. Cada cambio se escribe en la
tabla de su `auto()`, en un paso de deshacer. Solo si la tabla está
escrita tal cual en la llamada: una que sale de una variable se ve
(«solo lectura») y el panel dice cómo pasarla a literal.

**Lo que vale ahora.** Con una lane, el panel de efectos pone junto a su
parámetro lo que suena en este momento, con su unidad y una barra:
`› LP 3000 Hz q0.71 ∿cutoff ▸631 Hz ██░░░`. Lo de `▸`, en el color de
acento, es el valor en vivo (lo que calcula el motor, unas 33 veces por
segundo); lo de delante (`LP 3000 Hz`) es lo escrito, que no cambia. Igual
el volumen (`vol ▸0.30∿`), el pan (`pan ▸+0.30`) y los envíos (`→
d▸0.30`). Un `∿` sin `▸` es un `ramp()` o un `lfo()`. El texto del código
no se toca nunca por esto, y el redondeo de lo que se ve no cambia lo que
suena.

**5. Grabarla tocando.** F1 «Grabar lanes (touch)» la arma: con el
transporte en marcha, un mando MIDI asignado con MIDI learn a un
parámetro con lane (se oye mientras se mueve) o arrastrar en vertical
sobre su curva graba lo que se toca. Al soltar (o con el mando quieto
0,6 s), la toma se simplifica y sustituye a los puntos de ese tramo.

**Quién manda.** Un parámetro tiene una sola curva: un `auto()` sustituye
al `ramp()`, `lfo()` o `macro()` que tuviera. Sobre la lane:

- el `~` de un paso (`3~800`) manda sobre la lane del primer filtro desde
  ese golpe hasta el siguiente;
- en lo que un golpe lee al nacer (la forma de un corte: `bend`, `attack`,
  `release`...), lo que diga el paso entre llaves (`1{bend=7}`) manda en
  ese golpe; los demás siguen la lane;
- `{lp=800}` en un paso no toca la lane: es otro filtro, solo en la voz de
  ese golpe y antes de los de la pista;
- un mando MIDI asignado con MIDI learn se aplica encima según su peso
  mientras se mueve, y luego la lane vuelve a mandar.

Límites:

- 32 lanes por canción y 64 puntos por lane; pasarse es un error (y sigue
  sonando lo anterior). `pista:auto_clear()` libera las de la pista,
  `pista:auto_list()` dice cuáles tiene y una misma `lane()` puede ir en
  varios parámetros.
- Una lane solo se edita desde el panel (ratón, teclas, touch) si su tabla
  de puntos está escrita tal cual dentro de la llamada a `auto()`: una que
  sale de una variable o de una función se ve en «solo lectura», y el
  panel explica cómo pasarla a literal (copiar sus puntos en la llamada).
- Fuera de una pista, `lane(puntos, opciones)` es la misma curva para
  ponerla donde va un `ramp()` (un grupo, los efectos de un corte), pero
  no se edita desde el panel.
- Al grabar tocando con el ratón, la toma no se oye hasta que se escribe
  (con un mando sí, mientras se mueve).

> **Usado en el tutorial:** [paso 11, Un bajo que no choque con el bombo](PRIMERA-CANCION.md#paso-11-un-bajo-que-no-choque-con-el-bombo).

### Una macro para el subidón

Una macro mueve varios parámetros a la vez, cada uno en su rango. Aquí,
«tension» abre el filtro del break, sube su envío a la reverb y el
feedback del delay. Muévela con «Macros» en la paleta (←→) o con un mando
MIDI (`[midi] macros = [21]`); recargar no la devuelve a su sitio
(`macro_init` pone el valor de partida al cargar por primera vez, al
exportar y cuando cambias su valor en el script). Hay 8 macros
como mucho, y una macro es la curva de su parámetro: no se suma a un
`ramp()`, un `lfo()` ni una lane en el mismo sitio.

```lua
-- 16-macro-subidon.lua
bpm(170)
macro_init("tension", 0)
bus("delay", { time = "3/16", feedback = macro("tension", 0.2, 0.7) })
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("lowpass", { cutoff = macro("tension", 600, 12000), q = 1.5 })
  :send("reverb", macro("tension", 0, 0.35))
  :send("delay", 0.2)
```

### Varias pistas

Una pista para el break, otra que refuerza el bombo y otra con charles
agudos y sucios. Cada pista tiene su volumen y sus efectos; el limitador
del final evita que la suma pase de ±1, pero conviene dejar margen.

```lua
-- 08-varias-pistas.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  :fx("filter", { type = "lowpass", cutoff = 6000 })
  :every(4, function(c) c:reverse() end)
  :gain(0.7)

track("kick", amen:slice_at(1))
  :steps("x . . .  . . . .  x . x .  . . . .")
  :gain(0.4)

track("hats", amen:slice_at(2))
  :steps(". . x^12 .  . . x^12 .  . . x^12 .  . . x^12 x^12r2")
  :fx("highpass", { cutoff = 2000 })
  :fx("bitcrush", { bits = 6, downsample = 2 })
  :gain(0.3)
```

### Ensuciar solo la caja (efectos por corte)

`cortes:fx(cuál, efecto, { ... })` pone un efecto solo en un corte (o en
varios: número, etiqueta o lista). Los demás golpes suenan exactamente
igual; cada golpe de la caja pasa por su bitcrusher y su filtro y luego
por los efectos de la pista. Vale para todas las pistas que usan `amen`
y para sus pads. El panel de efectos dice `◇ 3 snare › crush 6b ÷1 · LP …`.

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
amen:name(1, "kick"):name(3, "snare")
amen:fx("snare", "bitcrush", { bits = 6, downsample = 2 })
amen:fx("snare", "lowpass", { cutoff = lfo("2 compases", 1500, 9000) })
amen:fx({ "kick", 5 }, "gain", { level = 0.8 })
track("drums", amen)
  :steps("kick . snare .  3 . 4 .  5 6 snare .  7 . 8 .")
  :fx("highpass", { cutoff = 40 })
```

Los envíos (`send`) son de la pista entera: para una caja con reverb,
sácala a su pista con `amen:slice_at(3)`, que se lleva sus efectos.

> **Usado en el tutorial:** [paso 6, Efectos en un solo corte](PRIMERA-CANCION.md#paso-6-efectos-en-un-solo-corte).

### Barridos: flanger, phaser y chorus

Tres efectos de pista que mueve un LFO. El **flanger** mezcla la señal
con una copia retardada unos ms (`delay`) cuyo retardo barre el LFO
(`depth`): el peine que se mueve, el «avión»; con `feedback` (de -0.95 a
0.95) silba más, y `invert = true` lo vuelve hueco. El **phaser** pasa la
señal por 2 a 12 filtros paso-todo (`stages`) cuya frecuencia barre el LFO
alrededor de `center` (`depth` octavas a cada lado): huecos más suaves que
el flanger. El **chorus** suma de 1 a 4 copias con retardos largos (10 a
30 ms) y su LFO desfasado, sin realimentación: ensancha y desafina un
poco.

El LFO va a `rate` Hz o, con `sync`, atado al compás (`"1/4"`, `"3/16"`,
`"2 compases"`, `"8 pasos"`, o un número `n`: n ciclos por compás), en
fase con la canción. `wave` es `"sine"` o `"tri"` y `phase` el desfase
del canal derecho en grados (0, mono; 90, ancho). `mix` 0 deja la señal
bit a bit como sin el efecto; 0.5 da los huecos más hondos. Todo lo
continuo admite `ramp()`, `lfo()`, `macro()`, lanes y MIDI learn.

```lua
-- 27-modulacion.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
amen:name(3, "snare")
-- El phaser también va en un corte: solo la caja barre.
amen:fx("snare", "phaser", { stages = 6, center = 1200, feedback = 0.5, mix = 0.5 })
track("drums", amen)
  :steps("1 . 2 .  snare . 4 .  5 6 2{phaser=0.7,stages=12} .  7 . snare .")
  -- Un barrido por compás, en fase con la canción.
  :fx("flanger", { sync = "1 compás", depth = 3, delay = 1, feedback = 0.6, mix = 0.5 })
  :gain(0.8)
track("pad", amen:slice_at(7))
  :steps("x _ _ _  _ _ _ _  x _ _ _  _ _ _ _")
  :fx("chorus", { voices = 3, depth = 4, rate = 0.5, mix = 0.5 })
  :gain(0.5)
```

Límites:

- **El flanger y el chorus van en la pista o en un grupo**, no en un corte
  ni en un paso: su línea de retardo ocupa 64 KB y no cabe en cada voz
  (error con la línea). El phaser sí va en `cortes:fx` y en las llaves
  (`2{phaser=0.7}`: el número es `mix`).
- La cola sigue sonando cuando acaba el golpe (con mucho `feedback`, más
  de un segundo) y se apaga sola; el pánico (F12) la corta en 5 ms.
- Cambiar `sync`, `wave`, `stages` o `voices` entra al compás sin
  suavizado; lo demás se desliza (~10 ms).
- Cada uno cuesta poco (de 0,2 a 0,8 % de un núcleo por pista en el i7 de
  desarrollo); el chorus de 4 voces es el más caro.

### Modulación por golpe

`ramp()`, `lfo()`, las macros y las lanes siguen el reloj de la canción.
Un **mod set** (`mod(nombre, {...})`) sigue el golpe: cada golpe o nota
que lo usa arranca desde cero sus envolventes, sus LFO y sus faders, y su
release empieza con el note-off (el final del paso y sus `_`). Lleva una
cadena por dominio, `vol`, `pan`, `pitch` y `cutoff` (un paso bajo por
voz), y cada cadena es una lista de dispositivos que se combinan en orden
(por defecto multiplican en `vol` y `cutoff` y suman en `pan` y `pitch`).
Se pone en la pista (`:mod`), en un corte (`cortes:mod`) o en un paso
(`8{mod=wobble}`): el paso manda sobre el corte y el corte sobre la
pista. En un sintetizador mueve el corte de su propio filtro (1 es su
corte; cada 0.1 menos, una octava abajo). Los dispositivos y sus
parámetros están en [`mod(nombre, cadenas)`](#modnombre-cadenas).

```lua
-- 28-mod-por-golpe.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
amen:name(3, "snare")
-- Cada golpe se cierra solo y el tercero de cada tres suena más.
mod("pluck", {
  vol = { { "ahdsr", a = 2, d = 180, s = 0.2, r = 60 },
          { "stepper", values = { 0.6, 0.6, 1 } } },
  cutoff = { input = 0.7, { "velocity", min = 0.7, max = 1 } },
})
-- La caja cae una quinta al sonar.
mod("drop", { pitch = { "fader", from = 0, to = -1, time = 120 }, range = 7 })
-- Un trino del filtro, solo en un paso.
mod("wobble", { cutoff = { input = 0.6, { "lfo", sync = "1/16", amount = 0.3, op = "add" } } })
amen:mod("snare", "drop")
track("drums", amen)
  :steps("1 . 2 .  snare . 4 .  5 6 2 .  7 . snare 8{mod=wobble}")
  :mod("pluck")
  :gain(0.8)
-- En un sintetizador, el mismo set abre y cierra su filtro con cada nota.
mod("bark", { cutoff = { { "ahdsr", a = 1, d = 150, s = 0.2 },
                         { "velocity", min = 0.6, max = 1 } } })
track("bajo", synth("acid"))
  :melody("c . c! .  eb . c .  g . c! .  bb . c .")
  :mod("bark")
  :gain(0.6)
```

Límites:

- **El cursor de un stepper es del set**, no de la pista: dos pistas con
  el mismo set lo avanzan entre las dos (un set para cada una si se
  quiere un cursor propio).
- Hasta 16 sets por canción, 8 dispositivos por cadena, 4 envolventes de
  puntos y 4 steppers (256 valores entre todos) por set.
- Se calcula cada 32 frames desde el golpe, en línea recta entre medias
  (el LFO llega a 50 Hz: es un movimiento, no un oscilador de audio).
- `pitch` no se mueve en los pasos con `%` (pitch sin cambiar la
  duración) ni con `bend`.
- Un set cambiado entra al compás; un golpe que ya suena sigue con el
  set con el que nació. Sin ningún `mod`, la canción suena bit a bit
  igual que antes.

### Editar un corte: duraciones, notas y deformaciones

Un corte se puede alargar, acortar, tocar como instrumento y deformar sin
copiar su audio: todo va en su forma (`cortes:set(i, { ... })`, para
todas sus pistas y pads) o en las llaves de un paso (`3{dur=1/8}`, solo
ese golpe; manda sobre lo del corte). En cuatro pasos:

**1. El mismo corte con tres duraciones.** `dur` es la duración: ms (un
número), una figura (`"1/8"` es una corchea, sea cual sea el compás) o
compases (`"2 compases"`), calculada al sonar con el tempo de ese
momento. `fit` dice cómo llega ahí: `"trim"` lo recorta con su cola
(`release`, sin clics), `"stretch"` lo estira o encoge sin cambiar el tono
y `"loop"` repite su tramo central (`loop_start` a `loop_end`, en ms desde
el inicio del corte) con un fundido en la unión (`crossfade`).

```lua
-- 17-corte-duraciones.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
-- La caja corta, el bombo estirado a una negra y el charles sostenido.
amen:set(3, { dur = "1/16", release = 20 })
amen:set(1, { dur = "1/4", fit = "stretch" })
amen:set(2, { dur = 300, fit = "loop", loop_start = 20, loop_end = 60 })
track("drums", amen)
  -- El paso 15 alarga su caja: dos corcheas en bucle.
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 3{dur=1/4,fit=loop} .")
```

**2. Un corte tocado a varias notas.** `cortes:instrument(i, {...})` toca
el corte `i` como un instrumento (polifonía, ADSR, acordes; los ms de
`loop` cuentan desde el inicio del corte). Sin `root`, su raíz es su tono
(YIN, como `cortes:note(i)`) con los cents corregidos; un golpe de
batería no tiene un tono claro, así que con el break se pone a mano. Por
defecto transpone como un sampler clásico (tono y duración a la vez);
con `keep = true` conserva la duración.

```lua
-- 18-corte-instrumento.lua
bpm(120)
local amen = sample("amen.wav"):slice(8)
-- Con una voz o un bajo, quita root: lo detecta.
local caja = amen:instrument(3, { root = "C3", voices = 4, adsr = { 2, 60, 0.7, 120 } })
local estirada = amen:instrument(3, { root = "C3", keep = true })
track("caja", caja):melody("c3 . e3 .  g3 . c3+e3+g3 _  . . a2 .  g2 . . .")
track("lenta", estirada):melody(". . . .  . . . .  c2 _ _ _  g2 _ _ _")
```

**3. Deformarlo al sonar.** `bend` es una curva de tono dentro del golpe
(semitonos; negativo cae) que llega en `bend_time` ms y se queda: el
bombo que baja del drum and bass. Admite `ramp()` y `lfo()`, que cambian
la curva golpe a golpe. `rev = true` lo da la vuelta (como `'`).

```lua
-- 19-corte-bend.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
amen:set(1, { bend = -12, bend_time = 180 })
amen:set(5, { bend = ramp(0, -24, "4 compases"), bend_time = 120 })
amen:set(8, { rev = true })
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 1{bend=7,bend_time=40}")
```

**4. Deformarlo al cargar.** `warp` dobla el tiempo dentro del corte sin
cambiar su duración ni su tono: un número dice lo que suena en la mitad
del tiempo (`0.3` empieza despacio y acelera; `0.7`, al revés) y una
lista de puntos `{ {x, y}, ... }` da la curva entera. `smear` lo difumina
con granos (0 nada, 1 todo granos). Los dos se calculan al guardar (unos
20 ms por segundo de corte), una vez: mientras, suena lo de antes, y la
pista los guarda para la carga siguiente. `formant` mueve el timbre sin
cambiar la nota (en tiempo real, en los golpes con `%` o sin pitch; el de
la pista, `pista:formant(n)`, hace lo mismo con todos sus golpes).

```lua
-- 20-corte-warp.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
amen:set(3, { warp = 0.3 })
amen:set(7, { warp = { {0.25, 0.4}, {0.5, 0.45}, {0.75, 0.9} }, smear = 0.3 })
amen:set(2, { formant = 5 })
track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 3{smear=0.8} .")
```

Límites:

- **Transponer material percusivo o con mucho ruido** (`keep`, `%`,
  `fit = "stretch"`) suena artificial: los granos alineados buscan un
  periodo que un golpe no tiene. Para melodías con bombos o cajas, el
  sampler clásico (sin `keep`, `^`), que cambia tono y duración a la vez.
  Para quedarte con el golpe transpuesto como un sample más (y darle
  luego la duración que quieras con `dur` y `fit = "trim"`), tócalo con
  `^`, [remuestrea](#renderizar-a-wav) la pista y vuelve a cortar el WAV
  que sale: el cambio queda en el audio, sin granos.
- **`formant`, `stretch` y `smear`** van mejor con material tonal (voz,
  bajo, sintes) que con percusión: en un golpe corto emborronan el ataque.
- `bend` no va con `%` ni con `fit = "stretch"` (sus granos leen a un tono
  fijo); `dur` no va con `play = "loop"` (para sostener, `fit = "loop"`).
- Con `keep`, cada voz de un instrumento cuesta unas cinco veces más que
  como sampler: con más de 8 a la vez, baja `voices`.
- La vista del sample enseña el corte original, no el deformado.

> **Usado en el tutorial:** [paso 8, Abrir un instrumento](PRIMERA-CANCION.md#paso-8-abrir-un-instrumento).

### Que el break deje sitio al bombo (EQ dinámico y sidechain)

Un EQ fijo (`fx("eq")`) quita una zona siempre; el dinámico (`fx("dyneq")`)
solo mientras hace falta. Con `sidechain`, la banda de una pista baja solo
cuando suena fuerte en ella otra: aquí los graves del break se apartan
mientras pega el bombo y vuelven en cuanto acaba, y los medios del break
se calman solos cuando un golpe se pasa de fuerte. El análisis de choques
(«Choques de frecuencia») dice qué banda y qué pistas.

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("kick", amen:slice_at(1))
  :steps("x . . .  . . . .  x . x .  . . . .")
  :gain(0.5)

track("drums", amen)
  :steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
  -- Graves: −6 dB como mucho, solo mientras suena el bombo.
  :fx("dyneq", { freq = 80, q = 1, range = 6, threshold = -30,
                 attack = 2, release = 80, sidechain = "kick" })
  -- Medios: se escucha a sí misma y baja si un golpe pasa de −18 dB.
  :fx("dyneq", { freq = 1500, threshold = -18, range = 4 })
  :gain(0.7)
```

El bombo puede estar en mute y seguir mandando (un «bombo fantasma» que
solo empuja). Una pista no puede escucharse a sí misma por sidechain (sin
`sidechain` ya lo hace) ni en círculo (a escucha a b y b a a).

Para ver cuánto baja y cuándo, F1 «Vista del sidechain» (sección 2).

> **Usado en el tutorial:** [paso 11, Un bajo que no choque con el bombo](PRIMERA-CANCION.md#paso-11-un-bajo-que-no-choque-con-el-bombo).

### Un bajo que cede con cada bombo (sidechain)

El caso típico: el bombo y el bajo en los mismos graves. Paso a paso:

1. Carga la canción y ponla en marcha; F1 «Solapes de frecuencia en vivo».
   Si chocan, sale «kick × bajo: 63-125 Hz» arriba de la lista y sus
   celdas en rojo.
2. Si el que cede no es el bajo, di quién manda: `priority({ "kick" })`.
3. Con el choque elegido, Enter inserta la sugerencia de sidechain (o
   escríbela): el bajo baja con cada golpe del bombo y vuelve solo.
4. Ctrl-S guarda y carga; entra al compás. La matriz se aclara en esas
   bandas y la «Vista del sidechain» enseña la reducción con cada golpe.

```lua
bpm(170)
priority({ "kick" })
local amen = sample("amen.wav"):slice(8)

track("kick", amen:slice_at(1))
  :steps("x . . .  . . x .  x . . .  . . . .")

track("bajo", amen:slice_at(3))
  :steps("1 _ _ _  1 _ _ _  1 _ _ _  1 _ _ _")
  :gain(0.6)
  -- Por patrón: −9 dB con cada golpe del bombo, en 5 ms, y vuelta en
  -- 180 ms; solo por debajo de 150 Hz.
  :sidechain("kick", { depth = -9, attack = 5, release = 180, band = 150 })
```

**Qué parámetros usar:**

| Parámetro | Por patrón | Por audio | Para empezar |
|---|---|---|---|
| `depth` | lo que baja con cada golpe | lo más que baja | −6 a −12 dB (un bajo bajo un bombo); −3 si solo se quiere aire |
| `attack` | ms hasta abajo, en línea recta | polo del ataque | 2-10 ms; 0 corta en seco (puede chasquear) |
| `release` | ms exactos hasta volver | polo de la vuelta | lo que dura el cuerpo del bombo: 120-250 ms; al tempo, una corchea (a 170, 176 ms) |
| `curve` | `linear`, `exp` (vuelve deprisa), `smooth` (se queda abajo y sube suave) | — | `smooth` para el «bombeo» clásico |
| `threshold`, `ratio`, `knee` | — | desde qué nivel, cuánto, y lo suave | −30 dB, 4, 6 dB |
| `filter` | — | paso bajo del detector | 150 Hz: que solo le importe el bombo de un break |
| `band` | solo por debajo de estos Hz | igual | 120-200 Hz para un bajo; sin `band`, la pista entera (un pad) |
| `tap` | `post`: en mute no baja | igual | `pre` (por defecto) para un «bombo fantasma» en mute |

**Por patrón o por audio.** Por patrón es exacto y sin retraso: lo dispara
el golpe del secuenciador del bombo, aunque el bombo suene flojo o esté en
mute; no ve los golpes que toques a mano ni lo que no sea un golpe (la cola
de un sample largo). Por audio (`mode = "audio"`) escucha lo que suena de
verdad (también un break entero, o una pista congelada): con `filter`, solo
sus graves; tiene la latencia de su detector (RMS de 10 ms) y del ataque.

Un mismo bombo puede empujar a varias pistas. En círculo (el bajo empuja al
bombo y el bombo al bajo) es un error al cargar, como una pista que no
existe o, por patrón, un bombo congelado (ya no tiene golpes). Sin ningún
`:sidechain`, todo suena exactamente igual que antes.

### Una canción entera con secciones

En vez de un loop plano, secciones con nombre encadenadas en una línea de
tiempo. Las pistas se definen fuera; cada `section()` cambia, solo para
ella, lo que haga falta (patrón, efectos, `mute`, `solo`) o añade pistas
suyas. `arrange()` dice el orden y los compases de cada una. Dentro de
una sección todo cuenta desde su primer compás: el `fill` cada 4 de abajo
cae al final de cada 4 compases del drop, empiece donde empiece.

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)

track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")
track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")

section("intro", function()
  track("drums"):mute()
  track("kick"):fx("lowpass", { cutoff = ramp(300, 6000, "4 compases") })
end)

section("drop", function()
  track("drums"):fill("stutter", 4)
end)

section("break", function()
  track("kick"):mute()
  track("drums"):steps("1 . . .  . . 3 .  . . . .  5 . . .")
end)

arrange({ {"intro", 4}, {"drop", 8}, {"break", 2}, {"drop", 8} })
```

Cada cambio de sección entra al empezar un compás y entero. Al acabar, la
línea de tiempo vuelve a empezar. En vivo, desde el modo tocar, `]` y `[`
saltan a la sección siguiente o anterior y `l` repite la que suena (otra
vez, vuelve a la línea de tiempo); la paleta tiene lo mismo y «Saltar a
una sección» (`seccion drop` en la línea de órdenes). Los saltos entran
en el compás siguiente. Encima de la vista del sample, una fila enseña la
línea de tiempo con la sección que suena resaltada y el compás por el que
va (`intro 4 │ ▶ drop 3/8 │ break 2`, con `⟳` si se repite); el tracker y
los paneles enseñan las pistas de esa sección. Recargar el script a mitad de canción
sigue por la misma sección y el mismo compás; si esa sección ya no está,
vuelve al principio y lo avisa. `exportar` (y `--render` sin `--bars`)
graba la línea de tiempo entera, hasta 256 compases. Sin `arrange()` suena
solo la primera sección, como una canción de siempre.

> **Usado en el tutorial:** [paso 12, Variación y estructura](PRIMERA-CANCION.md#paso-12-variación-y-estructura).

### Variantes A/B

Dos versiones de una parte para compararlas en vivo: `variant()` dice qué
cambia en la B (de una sección o de una pista suelta) y la A es lo
escrito. `v` en el modo tocar (o «Alternar variante A/B» en la paleta)
pasa de una a otra al empezar el compás siguiente; la cabecera dice
`variante A` o `variante B`. Con secciones, la canción sigue por la misma
sección y el mismo compás. Recargar conserva la que suena, y exportar
graba esa.

```lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . 2 .  3 . 4 .  5 6 2 .  7 . 8 .")

-- Una pista suelta: la B con otro patrón.
variant("drums", "B", function(t)
  t:steps("1 . . 1  . . 3 .  1 . 5 .  . 3 . 6")
end)

section("intro", function() track("drums"):mute() end)
section("drop", function() end)
-- Una sección: la B del drop añade un bombo.
variant("drop", "B", function()
  track("kick", amen:slice_at(1)):steps("x . . .  x . . .  x . . .  x . . .")
end)

arrange({ {"intro", 4}, {"drop", 8} })
```

> **Usado en el tutorial:** [paso 12, Variación y estructura](PRIMERA-CANCION.md#paso-12-variación-y-estructura).

## 7. Solución de problemas

### Los colores del código se ven mal

- **Cursiva rota o en otro color**: algunas terminales (o tmux sin
  `terminal-features` de cursiva) dibujan la cursiva con otro color o en
  vídeo inverso: `[editor] sintaxis_cursiva = false`. Lo mismo con la
  negrita (`sintaxis_negrita`).
- **Colores apagados o raros dentro de tmux**: tmux no pasa `COLORTERM`;
  si tu terminal tiene truecolor, pon `sintaxis_colores = "truecolor"` (o
  `set -g default-terminal "tmux-256color"` y `set -as terminal-features
  ",*:RGB"` en tmux). En una consola de 16 colores, `"16"`.
- **Fondo claro**: `paleta = "clara"` o `"catppuccin-latte"` pintan su
  propio fondo en el editor; la oscura deja el de la terminal. Si con
  Latte ves el texto gris sobre negro, mira que no tengas
  `fondo = "terminal"`.
- **Sin colores**: mira si tienes `NO_COLOR` puesta, si la interfaz va en
  ASCII (`LANG` sin UTF-8) o `[editor] sintaxis = false`.

### Cortes mal detectados

- **Mira dónde caen.** `--render` con `--pattern` imprime la lista de cortes
  con su posición en ms, y la interfaz los marca sobre la forma de onda.
- **Faltan golpes juntos** (flams, redobles): baja la separación mínima con
  `--min-gap`, por ejemplo `--min-gap 25`. Al revés, si salen cortes de
  más en un mismo golpe, súbela.
- **Cortes que caen en la cola de un bombo** o charles débiles que no
  aparecen: usa el detector por flujo espectral (el de por defecto,
  `--detector flux`). `--detector energy` es el antiguo y falla justo ahí.
- **Pedir menos cortes** (`slice(6)` en vez de `slice(8)`) se queda con los
  golpes más fuertes.
- En Lua, `:slice(n)` usa siempre el detector por flujo con 40 ms; los
  ajustes `--min-gap` y `--detector` son de la línea de comandos. Para
  probarlos, renderiza el WAV con `--pattern` y mira la lista de cortes.

### Los cortes editados en la onda no se guardan

- **Se guardan con el script**: lo que mueves en la onda se escribe en la
  llamada `slice(...)` del código (el editor marca cambios sin guardar);
  Ctrl-S lo guarda. Si sales sin guardar, el aviso de cambios sin guardar lo
  dice.
- **«no se puede guardar en el código»**: la llamada no está escrita tal
  cual (el número sale de una variable, la tabla de una función, o hay dos
  llamadas iguales en la misma línea). Escríbela dentro de la llamada, como
  `slice(8)` o `slice({ {0, 120}, {120, 250} })`, y vuelve a editar.
- **«carga antes (Ctrl-S)»**: has escrito desde la última carga; la
  posición de la llamada es la del texto cargado.
- **«el código lo cambia después de slice()»**: un `:move()`, `:add()` o
  `:remove()` después de `slice()` cambia ese corte; quítalo o edítalo ahí.
- **Con la ventana del editor aparte**, el cambio llega a esa ventana y se
  guarda desde ella (Ctrl-S allí).

### La ventana aparte del editor no tiene lo que escribí

Debe mostrar lo mismo que el editor de la principal, guardado o no (ver
«Qué abre la ventana aparte», en «El editor en su propia ventana»). Si
dice «no existe…», el script o el proyecto ya no está en esa ruta:
guárdalo desde la principal y vuelve a abrirla con F1 «Abrir el editor en
su ventana». Si dice que contesta la principal de otro script, ciérrala y
ábrela desde la principal de tu canción. Si dice «la carpeta de la
terminal no existe», corrige o quita el `--directory` de `[editor]
terminal`. Antes de este arreglo, la principal pasaba la ruta relativa y
una terminal que arrancaba en otra carpeta abría la plantilla.

### El explorador sale vacío o no veo mis samples

Mira las raíces (`[proyecto]`, `[global]`, `[script]`; ver «El
explorador de archivos»). Para ver una carpeta de samples compartida,
ponla en `config.toml`:

```toml
[samples]
carpeta = "~/songsproject/samples"
```

Una raíz que no existe dice «no existe:» con su ruta completa; una
carpeta sin nada que enseñar, «(vacía: …)». El audio que no se carga sale
atenuado con «formato no soportado»: conviértelo a WAV (por ejemplo
`ffmpeg -i entrada.m4a salida.wav`). Lo nuevo en el disco sale con `R`.

### Un corte hace clic al empezar

Si el golpe empieza en un punto de la onda lejos del cero, el salto suena
como un clic corto (el fundido de entrada de 1,5 ms lo suaviza, pero con
graves o con la rejilla se sigue oyendo).

- **Lleva los inicios al cruce por cero**: `slice(8, { zero_cross = 2 })`
  o `slice_grid(16, { zero_cross = 2 })`. Cada inicio va al cruce más
  cercano a no más de esos ms (`true` es 2 ms; hasta 50). Sin la opción,
  los cortes son exactamente los de siempre.
- **Los ajustes a mano van al cruce**: con la opción, `move`, `add`, las
  teclas `,` `.` `<` `>` y arrastrar en la onda ponen el ms que elijas y el
  corte empieza en el cruce más cercano a él (el mensaje lo dice: «empieza en
  260 ms (cruce por cero en 259,4 ms)»). Lo que se escribe en el código es
  ya el cruce, así que con pasos de 1 ms en un grave muy lento las teclas
  pueden volver al mismo cruce: usa `,` `.` (5 ms) o arrastra.
- **Si no se mueve**: el sample no cruza el cero a esa distancia (un
  grave muy lento, o una señal con corriente continua). Sube el máximo, o
  prepara el sample con `sample(ruta, { fade_in = ... })` o un `highpass`.
- **Errores típicos**: `zero_cross = 80` («zero_cross es true, false o los
  ms de 0 a 50»), una clave mal escrita (`{ zero = 2 }`, «opción
  desconocida») o una curva (`ramp()` no vale: se aplica al cargar).

### No suena nada o no llega el MIDI

Ver «Si no suena nada», «Si no llega el MIDI» y «Auriculares y
Bluetooth» en «Dispositivos: audio y MIDI» ([sección 2](#2-atajos-de-teclado)):
el panel de dispositivos (F1 «Dispositivos») dice por dónde suena, con qué
latencia, y si llegan notas.

### Al pegar, todo queda en una línea

La interfaz pide el pegado entre corchetes al terminal; tmux, kitty,
foot, WezTerm, Alacritty, GNOME Terminal y xterm lo admiten. Si aun así
se pierden los saltos de línea, el terminal (o algo entre medias, como un
multiplexor antiguo) manda lo pegado como teclas sueltas que no llegan
juntas: pega con el método del propio terminal en vez de escribirlo por
otro programa, o carga el texto como archivo.

### Saturación

La suma de pistas pasa por un limitador suave: por debajo de 0,9 no toca
nada y por encima comprime hasta ±1 sin recortar. La cabecera tiene
a la derecha un medidor del **master** (la suma antes del limitador, con su nivel en
dB) que avisa con `LIMITADOR` (amarillo) cuando el limitador actúa y con
`SATURA` (rojo) cuando la suma pasa de ±1; el panel de efectos marca `SAT`
en la pista que se pasa de ±1 ella sola. Los avisos se quedan un segundo a
la vista; «Reiniciar medidores» (paleta) los quita. Si se nota apretado:

- baja el volumen de las pistas con `:gain()`, sobre todo cuando dos pistas
  tocan el mismo golpe a la vez (break + refuerzo de bombo);
- baja golpes concretos con `@` (`5@0.6`), o un corte en todos sus golpes
  con `cortes:fx(5, "gain", { level = 0.6 })`;
- recuerda que `@` y `:gain()` llegan hasta 4: más de 1 sube el volumen;
- el delay y la reverb (`:send()`, `bus()`) se suman al master antes del
  limitador: con mucho feedback y envíos altos, baja su `level` o los
  envíos. El panel de efectos enseña los envíos de cada pista (`→ d0.30
  r0.15`: delay y reverb).

### Errores comunes de Lua

Los errores salen con archivo y línea, en el editor y en la línea de
comandos. Mientras tanto sigue sonando lo anterior.

```text
song.lua:2: steps: el patrón necesita 16 pasos, tiene 4
```

El patrón tiene que tener exactamente 16 pasos (o los de `:length(n)`, que
va antes de `:steps()`). Rellena con `.`.

```text
song.lua:2: steps: el corte 9 no existe ("drums" tiene 8)
```

Has pedido un corte mayor que los que hay (o el detector encontró menos
golpes de los que pediste en `slice(n)`).

```text
song.lua:2: steps: paso 3 ("5^"): falta el número después de ^
```

Los sufijos `^`, `@` y `r` necesitan su número pegado: `5^7`, `5@0.5`, `5r4`.

```text
song.lua:4: steps: paso 3 ("snre"): la etiqueta "snre" no existe (hay: kick, snare, hat)
```

Una etiqueta mal escrita o que esa pista no tiene. Con `slice_at` la pista
solo conoce la etiqueta de su corte. Si la etiqueta está en el proyecto
pero para otro número de cortes, el mensaje acaba con `; la etiqueta «kick»
del proyecto es de slice(8) y este script usa slice(6)`: vuelve a
`slice(8)` o etiqueta de nuevo los cortes.

```text
song.lua:3: name(1, "x"): "x" ya es el corte 1 en la notación
```

Un nombre de etiqueta que choca con la notación: ni números, ni `x`, ni un
final en `r` y un número.

```text
song.lua:2: la pista "hats" no existe; defínela con track("hats", sample(...):slice(n))
```

`track("nombre")` con un solo argumento solo recupera pistas ya definidas.

```text
song.lua:2: argumento 2 no válido: userdata is not expected type
```

Has pasado a `track()` un `sample(...)` sin cortar: añade `:slice(n)`, o
`:slice_grid(1)` para el sample entero como un solo corte. (`:slice(1)` no
sirve para eso: su único corte empieza en el golpe más fuerte, que puede
no ser el primero, y lo de antes queda fuera.)

```text
song.lua:2: argumento 2 no válido: se esperaba f32 y llegó string
```

Un número entre comillas (`gain("0.5")`). En los métodos (`pista:gain(...)`)
el argumento 1 es la propia pista, así que el primero tuyo es el 2.

```text
song.lua:3: fx("filter"): parámetro desconocido "cutof" (admite: type, cutoff, q)
```

Errata en un parámetro de efecto.

```text
song.lua:1: .../mi_amen.wav: error leyendo WAV: No such file or directory (os error 2)
```

El WAV no está donde se busca: junto al script o en la carpeta `samples`
del proyecto (orden `muestras` para ver cuál es).

```text
song.lua:3: no se puede llamar a track() dentro de every()
```

Dentro de `every` solo se modifica el compás que recibe la función.

```text
pista "d": every/chance dan un ciclo de 77 compases (máximo 64)
```

`every(7)` y `every(11)` necesitan 77 compases para repetirse. Usa números
que se lleven bien (2, 4, 8, 16...).

```text
song.lua:1: ')' expected near <eof>
```

Error de sintaxis de Lua: falta cerrar un paréntesis, unas comillas o un
`end`.
as comillas o un
`end`.
nd`.
as comillas o un
`end`.
