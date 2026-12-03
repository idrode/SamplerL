# Hoja de ruta

Fases de trabajo después de los pasos 1-7 de `CLAUDE.md`: qué falta y en
qué orden. Se hacen en orden, una fase cada vez. Lo hecho, con su detalle
y las decisiones de diseño de cada fase, está en
[docs/ESTADO.md](ESTADO.md); el uso, en [docs/GUIA.md](GUIA.md) (referencia) y
[docs/PRIMERA-CANCION.md](PRIMERA-CANCION.md) (tutorial).

## Reglas comunes

- **Un registro único de la API** (`script/src/api.rs`): funciones, efectos,
  snippets y ayuda. Lo usan el autocompletado, la ayuda contextual, la
  validación y la guía (la sección de la API de `docs/GUIA.md` se genera
  desde él). Nada de listas duplicadas a mano.
- **Paleta de comandos** para las acciones nuevas, en vez de gastar atajos
  de teclado (quedan muy pocos libres).
- **Nada que reserve memoria en el hilo de audio** (y las demás reglas de
  arquitectura de `CLAUDE.md`).
- **Los cambios entran al compás**, con una excepción deliberada: al
  ajustar un número con el ratón, el valor de un parámetro que ya existe
  suena ya (o en el golpe siguiente, si el golpe lo lee al nacer); lo
  estructural, al compás. Ver «Ajuste en vivo» en
  [docs/ESTADO.md](ESTADO.md).
- **Todo lo nuevo con test**: render offline para el audio, backend de test
  de ratatui para la interfaz. Nunca la salida de audio real desde Claude
  Code.

## Fase A: editor ✅

Hecha: ver «Fase A» en [docs/ESTADO.md](ESTADO.md) y las secciones de atajos,
paleta, autocompletado y ayuda de `docs/GUIA.md`.

- Deshacer y rehacer.
- Comentar, duplicar y mover líneas.
- Snippets con salto entre campos con Tab: `amen`, `fill`, `ghost`,
  `intro`.
- Diagnóstico en vivo de la notación de `steps("...")`, con el paso erróneo
  subrayado.
- Autocompletado contextual con popup: tras `:`, dentro de `fx("...")`,
  nombres de WAV y nombres de pistas. Esc solo cierra el popup.
- Ayuda contextual de la función bajo el cursor.
- Paleta de comandos filtrable.

## Fase B: etiquetas de corte ✅

Hecha: ver «Fase B» en [docs/ESTADO.md](ESTADO.md) y la mini-notación,
`cortes:name` y los proyectos en `docs/GUIA.md`.

- Etiquetas para los cortes (`kick`, `snare`, `hat`...), guardadas en el
  proyecto.
- Usables en la notación: `steps("kick . snare .")`.

## Fase C: generadores y transformaciones ✅

Hecha: `euclid`, `rotate`, `reverse_pattern`, `mutate`, `shuffle`,
`scale` (con `:pitch` y `:melody`), `pista:swing`, `pista:humanize` y
`pista:fill`, en el registro de la API y en la sección 4 de
`docs/GUIA.md`. Ver «Fase C» en [docs/ESTADO.md](ESTADO.md).

- `euclid(k, n)`, `rotate`, `mutate(p)`, `shuffle` (con semilla).
- `scale("minor", "C")` para tocar melodías con cortes.
- Swing y humanize.
- `fill("stutter", cada N compases)`.

## Fase D: mezcla y cortes ✅

Hecha: mute y solo (`pista:mute()`, `pista:solo()`, paleta y `m`/`s`),
medidor del master con avisos de limitador y saturación, metrónomo
(`metronome()`, paleta; fuera de lo exportado salvo que se pida),
detección de BPM (`--detect-bpm`, `sample:detect_bpm()`, paleta),
preescucha de cortes por una voz aparte (←/→ en el modo tocar) y ajuste
manual de cortes en ms (`,` `.` `<` `>`, `cortes:move()`, guardado en el
proyecto). Ver «Fase D» en [docs/ESTADO.md](ESTADO.md).

- Mute y solo por pista.
- Medidores y aviso de saturación.
- Metrónomo opcional.
- Detección del BPM del break.
- Preescucha de cortes con las flechas.
- Ajuste manual de los cortes en ms, guardado en el proyecto.

## Fase E: estructura y versiones ✅

Hechas la grabación de lo tocado, las secciones con línea de tiempo
(`section()`, `arrange()`), el historial de versiones y el A/B de
variantes (`variant()`); detalle y decisiones en
[docs/ESTADO.md](ESTADO.md).

- Secciones con nombre y línea de tiempo: `section(nombre, función)` y
  `arrange({ {sección, compases}, ... })`, con el arreglo en el motor. ✅
- Historial de versiones del script con marca de tiempo: una por carga
  buena, sin duplicar, fuera del repositorio, «Versiones» en la paleta. ✅
- A/B de variantes: `variant(sección o pista, "B", función)`, alternar
  con `v` o la paleta al compás siguiente. ✅
- Grabar lo tocado en el modo tocar como un patrón de `steps`. ✅

## Fase F: biblioteca de bloques ✅

Hecha (antes que la E): `script::blocks`, paleta («Guardar la selección
como bloque», «Insertar un bloque», «Actualizar un bloque con la
selección», «Borrar un bloque», ranuras 1-9) y autocompletado. Ver
«Fase F» en [docs/ESTADO.md](ESTADO.md) y «Biblioteca de bloques» en
`docs/GUIA.md`.

Bloques de código reutilizables: trozos de script guardados en archivos
que se insertan como texto en el editor (nunca se cargan ni se enlazan
entre archivos: el script sigue siendo uno solo).

- Carpeta `blocks/` global (`~/.config/sampler/blocks/`) y otra del
  proyecto (`blocks/` junto al proyecto o al script), con archivos `.lua`
  con cabecera de nombre, descripción y etiquetas. Si falta la carpeta, se
  crea sin error.
- Paleta: guardar la selección como bloque (pide nombre y etiquetas),
  insertar un bloque (lista filtrable con vista previa), actualizarlo con
  la selección y borrarlo.
- Ranuras rápidas 1-9, estilo registros de vim, para guardar y pegar
  fragmentos al vuelo.
- Los bloques salen en el autocompletado junto a los snippets, con campos
  `${nombre}` que se rellenan saltando con Tab.
- Un bloque con Lua no válido no rompe nada: al cargarlo da el error de
  siempre y sigue sonando lo anterior.

## Fase G: lo que más cambia el sonido ✅

Hecha: `pista:length(n)`, `sample:stretch()`, `bus()` y `pista:send()`,
`:fx("compressor")` y `:fx("distortion")`, `ramp()`, `lfo()` y `~` en la
notación. Detalle y decisiones en «Fase G» de [docs/ESTADO.md](ESTADO.md);
uso en las secciones 3 y 4 de `docs/GUIA.md`.

Reglas de siempre, con especial cuidado en el motor: nada de reservas ni
mutex en el hilo de audio (cada cosa nueva entra en `no_alloc.rs`),
cambios en lotes atómicos al compás, código portable (x86_64 y ARM64, sin
intrínsecos ni `target-cpu=native`; dependencias de C/C++ solo tras una
feature opcional), tests de render offline con semilla fija, y la guía y
`docs/ESTADO.md` al día si cambia la notación o el motor.

1. **Longitud variable de patrón por pista** (`pista:length(n)`: 12, 24,
   32 pasos...), con polirritmia entre pistas. Toca el motor, la
   mini-notación, el diagnóstico en vivo, el tracker y el autocompletado.
   Con `length(16)` la salida es idéntica bit a bit a la de antes.
2. **Time-stretch al BPM del proyecto sin cambiar el tono**:
   `sample:stretch(bpm_origen)`, o automático con `detect_bpm`. En Rust
   puro (Rubber Band, si algún día, tras una feature opcional).
3. **Delay sincronizado al tempo y reverb como envíos**: divisiones 1/4,
   1/8 y 1/16 con feedback; `pista:send("delay", nivel)` y parámetros
   globales de cada bus en el registro. Buffers fijos.
4. **Compresor y distorsión** como efectos de pista.
5. **Automatización**: `ramp(desde, hasta, "4 compases")`,
   `lfo(frecuencia, mín, máx)` y valores por paso (parameter locks) en la
   mini-notación, por ejemplo el cutoff. Cuantizada al compás,
   determinista y sin clics (parámetros suavizados).

## Fase H: cortes y breaks ✅

Hecha: `pista:mode()`, `pista:choke()`, `cortes:set()` (ataque, cola,
pan, parte que suena, bucle e ida y vuelta), `sample:slice_grid()`,
`cortes:add()`/`remove()` y partir/unir desde la paleta, remuestreo
(`remuestrear`, `--track`) y `sample(ruta, { trim, normalize, fade_in,
fade_out })`. Detalle y decisiones en «Fase H» de
[docs/ESTADO.md](ESTADO.md).

- Grupos de choke y modos one-shot/gate, con envolvente por corte (ataque
  y cola).
- Cortar por rejilla (8 o 16 divisiones iguales) y añadir o borrar cortes a
  mano, además de moverlos.
- Pan y duración por corte, ping-pong y bucle dentro de un corte (con
  fundido en el salto, añadido después: ver «Mejoras sueltas»).
- Resampling: grabar la salida de una pista (o del master) como un sample
  nuevo reutilizable en el proyecto, por render offline.
- Normalizar, recortar el silencio y poner fundidos al importar un sample.
- ✅ **Efectos por corte** (añadido después de la fase K):
  `cortes:fx(cuál, nombre, parámetros)` pone un efecto de pista (o el nuevo
  `gain`) solo en un corte o en varios, por número, etiqueta o lista, con
  `ramp()`/`lfo()`; estado propio por voz y bit a bit igual sin ellos. Los
  envíos por corte se quedaron fuera (ver «Fase H» de
  [docs/ESTADO.md](ESTADO.md)).

## Fase I: comodidad ✅

Hecha: explorador de samples, tap tempo, `bpm_ramp()` y `meter()`,
`config.toml` (teclas, colores y `[midi]`), entrada MIDI (notas y reloj),
`pista:midi()` hacia un synth y ranuras que persisten. Detalle y decisiones en
«Fase I» de [docs/ESTADO.md](ESTADO.md).

- Explorador de samples en la interfaz, con preescucha.
- Entrada MIDI (notas que disparan cortes) y reloj MIDI; salida MIDI hacia
  Surge XT.
- Tap tempo, rampas de BPM y cambios de compás.
- Teclas y colores configurables en un archivo.
- Ranuras 1-9 que se guardan entre sesiones.

## Fase J: EQ y choques de frecuencia entre pistas ✅

Hecha: `:fx("eq")` (4 bandas, campana y estantes, con `ramp`/`lfo`), el
análisis de choques (`--analyze-masking` y «Choques de frecuencia» en la
paleta), `priority()` con sus sugerencias de recorte y aplicarlas desde la
paleta tras confirmarlo; después, el EQ dinámico con sidechain por bandas
(`:fx("dyneq")`). Ecualizar cada pista y encontrar dónde se pisan
dos pistas (masking): el análisis se hace offline, en el hilo de control, y
nunca cambia el script sin confirmación. Detalle y decisiones en «Fase J»
de [docs/ESTADO.md](ESTADO.md); uso en «Choques de frecuencia entre
pistas» de `docs/GUIA.md`.

Reglas de siempre: registro único de la API (autocompletado, ayuda y guía),
nada de reservas en el hilo de audio (lo nuevo del motor en `no_alloc.rs`),
las huellas de `golden.rs` idénticas si no se usa nada nuevo, código
portable en Rust puro (x86_64 y ARM64), tests de render offline y nunca la
salida de audio real.

1. ✅ **Efecto de pista `eq`**: EQ paramétrico de hasta 4 bandas (campana,
   estante grave y agudo) con biquads; parámetros en el registro con rangos
   y valores por defecto, con `ramp` y `lfo`, suavizados y sin reservas en el
   callback. Tests de respuesta en frecuencia medida y salida idéntica bit a
   bit sin cambios.
2. ✅ **Análisis offline de choques** (`rustfft`): cada pista renderizada en
   solo, espectro en tercios de octava en ventanas de ~50 ms y, por pareja de
   pistas y banda, una puntuación de choque ponderada por energía. Un ciclo
   completo de la canción, con el tope de compases de la exportación.
3. ✅ **Informe**: `tui --script x.lua --analyze-masking` y una acción de la
   paleta con la tabla pareja × banda, sin tocar el audio.
4. ✅ **Prioridad entre pistas**: `priority({ "kick", "snare", ... })` (por
   defecto manda la más fuerte) y sugerencias de recorte (como mucho 4, de 2
   a 4 dB) en la pista de menor prioridad.
5. ✅ **Aplicar**: la paleta inserta el `fx("eq", {...})` sugerido en el
   script, tras confirmarlo.
6. ✅ **EQ dinámico y sidechain por bandas** (de las ideas): `:fx("dyneq",
   { freq, threshold, range, sidechain = "kick" })`, una banda que baja solo
   mientras suena fuerte en ella la propia pista u otra; sin reservas en el
   callback y con las huellas de siempre si no se usa.

## Fase K: melodías con samples ✅

Hechos los ocho puntos: la interpolación del pitch, el instrumento
(`sample:instrument()`, `pista:melody()`, `_` y acordes en la notación),
el pitch sin cambiar la duración (`%` y `keep`), granular y congelar
(`:grains()`, `:freeze()`), tocarlo en vivo, la salida MIDI de sus notas,
el diagnóstico en vivo de `melody` y los formantes (`formant`). Detalle y decisiones en «Fase K»
de [docs/ESTADO.md](ESTADO.md).

Reglas de siempre: registro de la API (autocompletado, ayuda y guía), nada
de reservas en el hilo de audio (cada cosa nueva en `no_alloc.rs`), las
huellas de `golden.rs` idénticas si no se usa nada nuevo, código portable
(x86_64 y ARM64), tests de render offline y nunca la salida de audio real.

1. ✅ **Mejor interpolación para el pitch**: cúbica o sinc corta, elegida
   midiendo el aliasing de un seno agudo subido +12 y +24 semitonos. Con
   pitch 0, idéntico bit a bit.
2. ✅ **Instrumento**: `sample("x.wav"):instrument({ root = "C3", loop =
   {inicio, fin}, voices = 4, adsr = {a, d, s, r} })`. Polifonía por pista
   con las voces limitadas y robo de la más antigua, envolvente ADSR por
   voz, bucle sostenido con fundido cruzado en el salto (sin clic) y nota
   raíz para que `:melody("c e g e")` toque cromáticamente respecto a ella.
3. ✅ **Pitch sin cambiar la duración**: transponer un corte o una nota
   manteniendo su duración: `3%7` por paso y `keep = true` en un
   instrumento (granos alineados en tiempo real, elegidos midiendo frente
   al WSOLA de `stretch`; bien hasta ±12).
4. ✅ **Granular y congelar**: leer el sample en granos (posición, tamaño,
   densidad, dispersión) para texturas y para congelar un instante:
   `pista:grains({ ... })` y `pista:freeze(pos)`, con semilla y con
   `ramp`/`lfo` en sus parámetros. Y en vivo: los pads y el MIDI de entrada
   abren una nube mientras se mantiene la tecla (ver «Nube en vivo» en
   [docs/ESTADO.md](ESTADO.md)).
5. ✅ **Tocar un instrumento en vivo** desde el modo tocar y desde el MIDI
   de entrada, con note on y note off: la nota arranca la envolvente y el
   note off dispara el release. Decide la pista seleccionada; en las
   pistas de cortes, todo igual.
6. ✅ **Salida MIDI de las notas de un instrumento** con `pista:midi(canal)`,
   con note on y note off al frame exacto.
7. ✅ **Diagnóstico en vivo de `melody("...")`** en el editor, subrayando la
   nota errónea.
8. ✅ **Formantes**: mantener o desplazar los formantes al transponer
   (que una voz subida no suene a ardilla): `pista:formant(n)` para los
   pasos con `%` y `formant = n` en un instrumento con `keep`; LPC por
   grano, elegido midiendo una vocal y una caja sintéticas.

## Fase L: editor en ventana propia ✅

Objetivo: poder abrir el editor de código en una ventana de terminal
independiente, para que el gestor de ventanas (Hyprland, por ejemplo) la
trate como cualquier otra: flotante, redimensionable y movible entre
workspaces. Y que el espacio que deja libre en la ventana principal lo
ocupen otras vistas.

Reglas de siempre: el motor y el modelo `Song` viven en un solo proceso (el
de la ventana principal); el editor nunca toca el audio, solo envía el
texto y sus órdenes. Todo con test (dos extremos simulados del protocolo,
backend de test de ratatui para las dos ventanas) y nunca la salida de
audio real.

### Parte 1: separación en dos procesos ✅

Hecha: ver «Fase L» en [docs/ESTADO.md](ESTADO.md) y «El editor en su
propia ventana» en [docs/GUIA.md](GUIA.md).

1. **`tui --edit x.lua` sigue igual**, en una sola ventana: sin socket ni
   nada nuevo si no se pide.
2. **Dos procesos, un motor**: la ventana principal (motor, estado, vistas,
   modo tocar, MIDI) y el editor (texto, deshacer, autocompletado,
   diagnóstico en vivo, paleta, ayuda contextual, bloques, ranuras,
   versiones) en procesos distintos, cada uno en su terminal, con las
   librerías `script` y `tui` compartidas.
3. **Socket Unix local** en `$XDG_RUNTIME_DIR/sampler/` (carpeta 0700,
   socket 0600, se rechaza a cualquier otro usuario por sus credenciales;
   nada de red). Protocolo de líneas de texto, versionado. Del editor a la
   principal: el texto, cargarlo y las acciones y órdenes de la paleta que
   tocan el motor; de la principal al editor: el texto que cambie ella
   (etiquetas, EQ sugerido, grabación...), los errores, avisos, compás,
   paso, pista y corte seleccionados y las etiquetas conocidas.
4. **Caídas y reconexión**: si el editor se cierra o se cae, la principal
   sigue sonando y se puede volver a abrir (recupera el texto); si cae la
   principal, el editor sigue editando y guardando y se reconecta solo
   cuando vuelve. El audio no depende del socket.
5. **Cargar igual que hoy**: una carga desde el editor entra al compás
   siguiente; si el código es inválido, sigue sonando lo anterior y el
   error se ve en el editor (regla 5).
6. **Lanzadores**: `tui --edit x.lua --split` arranca la principal y abre
   el editor en otra terminal con el comando de `[editor] terminal` de
   `config.toml` (p. ej. `kitty --class sampler-editor -e`);
   `tui --window-editor x.lua` conecta con una instancia ya en marcha (por
   SSH, en otro panel de `tmux`). Regla de ejemplo para Hyprland en la
   guía.
7. **Pegar** con la selección nativa del terminal: bracketed paste activado
   al entrar y quitado al salir (también con error o pánico), varias
   líneas con sangría tal cual y un solo Ctrl-Z para deshacer el pegado.

### Parte 2: vistas en el hueco del editor ✅

Hecha: ver «Parte 2» en «Fase L» de [docs/ESTADO.md](ESTADO.md).

1. ✅ **Layout sin editor en la principal**: con el editor fuera, su panel lo
   ocupan las vistas; con el editor dentro, el layout de siempre.
2. ✅ **Forma de onda grande** con los cortes numerados en su propia fila y
   dónde empieza cada uno (el loop, todavía no).
3. ✅ **Tracker con todas las pistas** a la vez, con las columnas al ancho
   que quepa.
4. ✅ **Mezclador** con medidores, volumen, mute/solo y envíos por pista.
5. ✅ **Tabla de choques de frecuencia** (la de `--analyze-masking`), si se
   ha calculado.
6. ✅ **Cambiar en caliente**: sacar el editor a su ventana y volver a
   meterlo desde la paleta sin perder el texto, el cursor ni el historial
   de deshacer.

## Fase M: resaltado en vivo del código al sonar ✅

Hechos los diez puntos, en cinco partes: posiciones de los tokens, paso
publicado por el motor, dibujado en el editor, protocolo del socket
(versión 3) y configuración y paleta. Detalle y decisiones (qué se
resalta en los patrones generados, la prioridad entre pistas, por qué
no hay recuadro) en «Fase M» de [docs/ESTADO.md](ESTADO.md); el uso, en
«Resaltado en vivo» de [docs/GUIA.md](GUIA.md).

Objetivo: como en Strudel, que en el editor se resalten, sobre el propio
código Lua, los trozos de la mini-notación de `steps()` que están sonando
en ese momento, con un color de fondo (o un recuadro, si la terminal lo
permite). Hoy el corte que suena se ve en la forma de onda, pero no en el
texto.

Reglas de siempre: el hilo de audio no reserva, no bloquea ni hace E/S;
todo con test (backend de test de ratatui y render offline); las huellas
de `golden.rs` idénticas; `no_alloc.rs` sin cambios, o ampliado si se toca
el motor; nunca la salida de audio real.

1. ✅ **Posición de cada token**: al cargar el script, cada token de la
   mini-notación guarda su posición en el texto (línea y columna de inicio
   y de fin). El motor ya sabe qué paso suena en cada pista; la interfaz
   une las dos cosas.
2. ✅ **El hilo de audio no cambia**: solo publica el paso actual por pista
   con atómicos (como el resto de `engine/src/status.rs`: sin reservas,
   mutex ni E/S). La interfaz lo lee a su ritmo.
3. ✅ **Sincronía**: usar la posición real del audio, no el reloj de la
   interfaz, y compensar la latencia de salida.
4. ✅ **Texto que ya no coincide con lo cargado** (cambios sin cargar): no
   resaltar, o resaltar solo lo que siga siendo seguro, para no marcar mal.
5. ✅ **Patrones sin texto literal** (`euclid`, `rotate`, `mutate`, `shuffle`,
   `fill`, `chance`, `every`): decidir qué se resalta (la llamada entera o
   nada) y documentarlo.
6. ✅ **Varias pistas a la vez**: un color por pista y la seleccionada, más
   intensa. Definir la prioridad si dos pistas coinciden en una línea.
7. ✅ **Retrigger (`rN`), notas alargadas (`_`) y acordes**: el token entero
   resaltado mientras dure.
8. ✅ **Configurable**: colores y estilo (fondo, subrayado, invertido) en
   `config.toml`; se activa y desactiva desde la paleta (F1).
9. ✅ **Editor en ventana propia**: el protocolo del socket (era la versión 2,
   `link::VERSION`) envía el paso actual a la ventana del editor; sube la
   versión del protocolo.
10. ✅ **Tests** con `TestBackend` y render offline; `golden.rs` intacto;
    `no_alloc.rs` sin cambios, o ampliado si se toca el motor.

## Fase N: automatización y efectos por paso en todo ✅

Hechas las cuatro partes. Objetivo: que se pueda automatizar todo lo que suena, no solo el filtro, y
poner cualquier efecto en un golpe concreto, desde el patrón y desde el
tracker. Detalle y decisiones en «Fase N» de [docs/ESTADO.md](ESTADO.md).

Reglas de siempre: registro único de la API (autocompletado, ayuda, guía,
paleta); el hilo de audio sin reservas, mutex ni E/S (`no_alloc.rs`
ampliado); `golden.rs` idéntico si no se usa nada nuevo; cambios por lotes
atómicos al compás; error con la línea y sigue sonando lo anterior;
portable (x86_64 y ARM64); el resaltado en vivo de la fase M con la
sintaxis nueva; versión nueva del protocolo del socket si cambia.

1. ✅ **Automatizar todo lo continuo**: cada parámetro de sonido del
   registro dice si admite `ramp()`/`lfo()` y cómo (`api::Auto`: continuo,
   por golpe, por grano o no, con el porqué); de ahí salen los errores, el
   autocompletado y la tabla «Qué se puede automatizar» de la guía. Nuevos:
   `ratio`, `attack` y `release` del compresor y del EQ dinámico, `bits` y
   `downsample` del bitcrusher, `:gain()`, el `:pan()` nuevo y `:send()` de
   la pista, y `feedback`, `level`, `size` y `damp` de los buses.
2. ✅ **Lo que se lee al nacer cada voz, por golpe**: el `:pitch()` nuevo
   de pista, la forma del corte (`attack`, `release`, `pan`, `length`,
   `crossfade` en `cortes:set`) y `:formant()`.
3. ✅ **Efectos por paso en la mini-notación**: `3{lp=800,q=4}{crush=6}`,
   con rampas del golpe (`200>4000`, `200>4000:4`); manda el paso sobre su
   corte, y el tracker, el diagnóstico, el autocompletado y el resaltado
   en vivo los entienden.
4. ✅ **El tracker editable**: cursor, añadir, cambiar y quitar los efectos
   de un paso, escribiéndolo en su token del texto (un paso de deshacer) y
   cargando; también con el editor en su ventana (protocolo sin cambios,
   versión 3).

## Fase O: motor de síntesis y primer instrumento (acid) ✅

Hechas las cuatro partes. Objetivo: un núcleo de síntesis en el motor que
sirva para varios instrumentos (después: pads, leads y wavetable sobre el
mismo núcleo, sin nada del 303 dentro) y el primero, un bajo ácido como el
del 303. Detalle y decisiones en «Fase O» de [docs/ESTADO.md](ESTADO.md).

Reglas de siempre: registro único de la API (autocompletado, ayuda,
guía); el hilo de audio sin reservas (`no_alloc.rs` ampliado); `golden.rs`
idéntico si no se usa nada nuevo; cambios por lotes atómicos al compás;
error con la línea y sigue sonando lo anterior; portable (Rust puro).

1. ✅ **Núcleo** (`engine::synth`, código propio y no `fundsp`):
   osciladores sine, saw, square con PWM, triangle y ruido, suboscilador y
   unison con detune; antialiasing con PolyBLEP al doble de frecuencia y
   diezmado (la sierra a 4 kHz, por debajo de -50 dB en un test); filtros
   paso bajo, alto y banda y un ladder de 4 polos con resonancia que
   autooscila y saturación, sin clics al moverlo y con `ramp`/`lfo`; ADSR
   de amplitud y de filtro; glide; voces reservadas al crear el motor;
   fases y ruido deterministas con semilla.
2. ✅ **En el motor**: `Pattern::with_synth`, accent (`!`) y slide (`/`)
   en la mini-notación, mono con legato en los slides, notas en vivo,
   paro, choke y MIDI de salida.
3. ✅ **Acid en Lua**: `synth("acid", { cutoff, res, envmod, decay,
   accent, dist, glide, wave, root, seed })` con `melody`, `scale`,
   `every`, `chance`, curvas en lo continuo y errores con la línea; la
   receta «Un bajo ácido» en la guía.
4. ✅ **Interfaz**: tracker con `!` y `/`, paneles, pads y MIDI de
   entrada, resaltado en vivo y autocompletado.
5. ✅ **Sub** (después, a petición): `synth("sub", {...})` (alias
   `"subbass"`), un subgrave limpio (seno por un paso bajo suave, mono,
   que arranca en el cruce por cero, con `tone`, `drive` antes del filtro,
   `glide`, `attack` y `release`), sobre presets genéricos en el motor.
6. ✅ **sh101** (después, a petición): `sh101{...}` (o `synth("sh101",
   {...})`), un monosynth de bajo y lead como el SH-101, sobre una voz
   analógica nueva en el núcleo: sierra y pulso de la misma fase con PWM
   (manual, LFO o envolvente), el bloque sub con sus tres modos (el pulso
   al 25 %, `sub_wave = "pulse25"`, nuevo en el bloque general), ruido; un
   ladder propio con saturación en cada etapa que autooscila afinado,
   pierde graves con la resonancia (`res_comp` lo compensa), sigue al
   teclado (`kbd`) y va al doble con `quality = 2`; paso alto fijo
   (`hpf`); una sola envolvente para el filtro y el VCA (`vca = env |
   gate`); mono con prioridad a la última nota y legato; portamento
   (`glide_mode = off | on | auto`); LFO (tri, square, random; libre o
   `lfo_sync` al compás) a la altura, al corte y al PWM; y `drift`. Dos
   recetas (bajo y lead) y un «Paso a paso» en la guía. Detalle y
   decisiones en «Después: el sh101» de [docs/ESTADO.md](ESTADO.md).

7. ✅ **kick** (después, a petición): `kick{...}` (o `synth("kick",
   {...})`), un bombo sintetizado mono y barato sobre una voz nueva del
   núcleo: un seno (con algo de triangular, `body`) con la fase acumulada
   desde la frecuencia de cada muestra, barrido de pitch exponencial de
   `sweep` a la nota en `sweep_t` (`sweep_curve`), volumen con ataque,
   cola (`tail`) y caída de 60 dB en `decay`, click de ruido filtrado
   (`click`, `click_t`, `click_tone`), saturación con `quality = 2` al
   doble contra el aliasing, paso alto fijo contra la continua, paso bajo
   (`cutoff`), `level` y `pan`; cada golpe en la misma fase (`phase`) y
   corta el anterior con un fundido (`choke`) en otra ranura; por paso,
   `!`, `/`, la velocidad y lo que cambia ese golpe (`{decay=...}`,
   `{lp=...}`...); cuatro sonidos de partida (`preset = "techno"`, `"sub"`,
   `"break"`, `"dist"`). Dos recetas (sobre un break, y con un bajo que
   cede por patrón) y un «Paso a paso» en la guía. Detalle y decisiones en
   «Después: el kick» de [docs/ESTADO.md](ESTADO.md).

8. ✅ **fm** (después, a petición): `fm{...}` (o `synth("fm", {...})`),
   síntesis por modulación de fase con un seno propio portable (el mismo
   resultado bit a bit en x86_64 y ARM64): hasta cuatro operadores con
   `ratio`, `fino`, `fijo` (frecuencia fija), `nivel` (volumen o índice de
   modulación, hasta 8 radianes), su envolvente, `vel` y `tecla`; siete
   algoritmos con sus dibujos en la guía; realimentación (`fb`) con la
   media de las dos últimas salidas; polifónico (8 voces, roba la más
   antigua; con `voices = 1`, mono con legato y glide), vibrato con
   retraso, paso bajo, `level` y `pan`; `quality = 2` contra el aliasing
   (medido); el nivel y el fino de cada operador y la realimentación,
   automatizables; por nota, su paso bajo; seis sonidos de partida
   (`preset = "piano_e"`, `"campana"`, `"metal"`, `"marimba"`, `"bajo"`,
   `"pad"`). Tres recetas (piano eléctrico, campana, bajo) y un «Paso a
   paso» en la guía. Detalle y decisiones en «Después: el fm» de
   [docs/ESTADO.md](ESTADO.md).
9. ✅ **Percusión sintética** (después, a petición): `snare{...}` (caja: dos
   senos con caída de pitch y un chasquido de ruido por un paso alto o banda),
   `hat{...}` (charles: seis cuadradas inarmónicas, ruido o los dos, paso
   alto de 24 dB/oct y paso banda, cerrado y abierto con `{open}` y el
   cerrado que corta el abierto), `clap{...}` (palmas: ráfagas de ruido y
   cola) y `tom{...}` (la voz del bombo con rangos de tom), dentro del núcleo
   y con un solo bucle de render; mono con choke, golpes iguales bit a bit
   salvo con `variacion` (determinista, desde `seed`), `quality = 2` contra el
   aliasing (medido), lo continuo automatizable, por paso las llaves de cada
   instrumento y cuatro sonidos de partida por instrumento. Y **redobles con
   rampa**: `xr8{vol=0.3..1,pitch=0..7,decay=10..80}`, el `rN` de siempre
   (posiciones exactas) con cada golpe en su parte de la rampa, resuelta al
   cargar. Dos recetas y la guía. Detalle y decisiones en «Después: la
   percusión sintética» y «Después: redobles con rampa» de
   [docs/ESTADO.md](ESTADO.md); inventario en
   [docs/PERCUSION-ESTADO.md](PERCUSION-ESTADO.md).

Queda para después, sobre el mismo núcleo: pads (polifónico con unison,
ataque y release largos) y wavetable.

## Fase P: sub-armónicos ✅

Dos capas: un bloque sub general en los sintetizadores de bajo y un
synth propio, `subharm`, inspirado en el Moog Subharmonicon (dos ejes de
división: frecuencia, f/n, y tiempo, 1/n del compás). Detalle y
decisiones en «Fase P» de [docs/ESTADO.md](ESTADO.md).

Reglas de siempre: el hilo de audio sin reservas (`no_alloc.rs` con subs
y con `subharm` a plena carga); `golden.rs` idéntico y, con `sub = 0`, el
audio de antes bit a bit; cambios por lotes atómicos al compás; error con
la línea y sigue sonando lo anterior; Rust puro; registro único de la API.

Decidido con el usuario antes de empezar: el sub va solo en los
sintetizadores (necesita la fase de un oscilador: un bajo de sample no la
tiene); por paso se escribe `{sub=...}` como parámetros de la nota (un
sintetizador no tiene cortes, así que «por corte» no aplica, y `{lp=800}`
sigue sin valer en un synth: sus voces no llevan cadena de efectos); en
`subharm`, `div` divide también en los osciladores principales (f/div); y
con el transporte parado, `rdiv` cuenta un compás virtual desde la nota.

1. ✅ **Bloque sub** (motor, registro, tests): `sub`, `sub_div`,
   `sub_wave`, `sub_pan`, `sub_drive`, sacado de la fase del oscilador con
   un contador, con PolyBLEP en la cuadrada; en la tabla y por paso.
2. ✅ **Documentación** del bloque sub.
3. ✅ **`subharm`, núcleo**: 2 osciladores de sierra y 2 subs por
   oscilador (6 capas), cada una con `div`, `level` y `pan`.
4. ✅ **Redisparo rítmico** (`rdiv`) y poliritmos sobre el reloj del
   compás.
5. ✅ **Presets, guía y documentación** de `subharm`.

## Fase Q: MPE (Roli Seaboard) y expresión por nota

Pedida por el usuario: pitch bend y presión **por nota** a parámetros de
los synths. Se hace después de la S. **A medias**: hecho lo que no depende
del aparato (los mensajes según la especificación MIDI y MPE, el motor,
Lua, la guía y una receta); falta comprobarlo con la salida de `aseqdump`
del Seaboard y decidir el synth polifónico. Detalle en «Fase Q» de
[docs/ESTADO.md](ESTADO.md).

Hecho:

1. ✅ **Mensajes**: `PitchBend`, `ChannelPressure`, `PolyPressure` y
   `Controller`, con canal (`tui/src/midi.rs`).
2. ✅ **Zonas MPE** (`tui/src/expression.rs`): canal ↔ nota, el maestro
   (canal 1) suma su bend, lo que trae el canal antes de la nota;
   `[midi] mpe` y `bend`.
3. ✅ **Motor**: `Command::NoteMod` (`Controller::note_mod`) y la
   expresión inicial en `SynthOn` (`synth_note_on_expr`), suavizadas y
   sin reservas (`no_alloc.rs`). La voz se identifica por su tecla (como el
   note off), no por un id devuelto.
4. ✅ **Lua**: `:mpe{ bend = "pitch", pressure = { "cutoff", range = 3,
   curve = 1.5 }, slide = "res" }`, registro, guía y la receta
   `14-mpe.lua`.

Falta:

- ⏳ **Datos reales**: el usuario ejecuta `aseqdump -p 24:0`
  (Seaboard RISE = cliente 24:0 en ALSA) tocando y pega la salida:
  canales, rango de bend, CC74, presión de canal o por nota. Anotarlo en
  `docs/ESTADO.md`. No construir sobre suposiciones.
- `tui/src/midi.rs` solo parsea notas y reloj: añadir `PitchBend`,
  `ChannelPressure`, `PolyPressure` y `Controller` (con canal), con tests
  de mensajes simulados.
- Zonas MPE: cada nota en su canal (2-16; el 1 es el maestro); asociar
  canal ↔ voz al entrar la nota y soltarla en el note off. `[midi] mpe =
  true|false` y rango de bend por nota (±48 en MPE por defecto).
- Orden `NoteMod` (voz, eje, valor) por la cola lock-free, suavizada, sin
  reservas (`no_alloc.rs`). `Engine::synth_note_on` devuelve el id de la
  voz.
- Lua: asignar ejes a parámetros, p. ej. `:mpe{ bend = "pitch", pressure
  = "cutoff", slide = "pw" }` (sintaxis propuesta, ajustable), con rango y
  curva. Los asignables son los continuos que admiten `ramp()`/`lfo()`
  (`api::Auto`). Registro, guía y receta.
- ⏳ `acid` y `sh101` son monofónicos (con acordes siguen a la última
  nota): decidir con el usuario si basta `subharm{ voices = n }` (lo que
  usa la receta) o hace falta otro synth polifónico.
- Si el Seaboard manda su rango de bend por RPN 0, leerlo de ahí en vez
  de `[midi] bend`.
- Pendiente opcional: `scripts/conectar-seaboard.sh`, que busque los
  puertos y conecte solo (a mano: `aconnect 24:0 129:0`; 129 es «sampler
  entrada», 128 «sampler salida»; los números cambian al reiniciar).

## Fase R: editor con ratón y modo vim (fase 1) ✅

Pedida por el usuario. Se hizo con la Q a medias (esperando al Seaboard).
Detalle y decisiones en «Fase R» de [docs/ESTADO.md](ESTADO.md).

1. ✅ **Ratón**: clic, arrastrar y rueda en el editor (también en la
   ventana de `--split`), `[editor] raton`.
2. ✅ **Modo vim**, fase 1: `[editor] modo = "vim"`, «Modo vim» en la
   paleta, el modo en el borde del editor; `jk` sale de Insert
   (`[editor] salir_insert`): Ctrl-[ es el mismo byte que Esc, y Esc va al
   modo tocar.

Lo pedido:

- **Ratón en el editor** (hoy no hay captura: `ratatui::init()` sin
  `EnableMouseCapture`): clic mueve el cursor (pantalla → fila/columna,
  con desplazamiento y líneas largas), rueda, arrastrar para seleccionar;
  también en `--split`. Documentar Shift+arrastrar para copiar con la
  terminal.
- **Modo vim** con `[editor] modo = "vim"` en la configuración (por
  defecto, el de ahora), y el modo en la barra de estado. Sobre
  `ratatui-textarea`, que no tiene modos.
- Fase 1 de vim: `h j k l w b e 0 $ gg G`; `i a o O A I`; `x dd yy p P`;
  `u` y Ctrl-R; `/` con `n` y `N`; `:w`. Sin macros, registros, `:s///`
  ni marcas; los operadores compuestos, Visual y `.` quedan para después.
- **Decidido por el usuario**: Esc sigue cambiando del editor al modo
  tocar, también en vim. Así que en Insert, Esc no vuelve a Normal: otra
  tecla sale de Insert (`jk` o Ctrl-[; preguntar cuál) y, en Normal, Esc
  pasa al modo tocar.
- Revisar la paleta, el autocompletado, Alt-G, Ctrl-F, F6/F7, los tests de
  pantalla y los de la guía que simulan teclas. Regenerar la guía
  (`ACTUALIZAR_GUIA=1 cargo test -p tui the_guide_lists_the_config`).

## Fase S: transporte con atajos y cue ✅

Pedida por el usuario; hecha antes que la Q y la R. Detalle y decisiones
en «Fase S» de [docs/ESTADO.md](ESTADO.md).

1. ✅ **Teclado**: Ctrl-Espacio y Shift-Ctrl-Espacio llegan como el mismo
   byte NUL sin ayuda de la terminal. Se piden también
   `DISAMBIGUATE_ESCAPE_CODES` y `REPORT_ALTERNATE_KEYS` (protocolo de
   kitty) y la guía explica las teclas extendidas de tmux; F9 hace lo
   mismo que Shift-Ctrl-Espacio cuando no se distinguen.
2. ✅ **Motor**: `Command::StartAt` (`Controller::start_at`), sin reservas
   (`no_alloc.rs`): arranca en un compás cualquiera con `every`, `ramp`,
   `lfo`, la rampa de tempo y la entrada de la línea de tiempo contando
   desde ahí como si la canción hubiera llegado.
3. ✅ **Interfaz**: Ctrl-Espacio marcha/paro desde el editor, el modo
   tocar y la ventana del editor (`--split`, por el socket);
   Shift-Ctrl-Espacio (o F9) fija el cue (el compás que suena o, parado,
   el del cursor del tracker; con secciones, la entrada); el cue en la
   barra de estado y en la línea de tiempo; «Borrar el cue» en la paleta.
4. ✅ **`--from <compás>`** en el render offline.

## Fase T: vista de ocupación por paso ✅

Hechas las cuatro partes. Pedida por el usuario, para ver los huecos entre pistas (breakcore,
sonidos que se alternan). Detalle y decisiones en «Fase T» de
[docs/ESTADO.md](ESTADO.md).

Reglas de siempre: hilo de audio sin reservas, mutex ni E/S (si se publica
algo del motor, con atómicos y `no_alloc.rs` ampliado); `golden.rs`
idéntico; cambios por lotes atómicos al compás; error con la línea y sigue
sonando lo anterior; portable (x86_64 y ARM64); versión nueva del
protocolo del socket si cambia; registro único de la API; tests con
`TestBackend` en varios tamaños y de ida y vuelta.

1. ✅ **Rejilla de ocupación** (solo lectura): una fila por pista, una
   columna por paso, golpe o silencio; debajo, cuántas pistas suenan en
   cada paso y los pasos vacíos resaltados. Con `:length(n)` distintos,
   varias vueltas y patrones generados (lo que sonará, del secuenciador y
   no del texto); el paso actual con la sincronía del resaltado de la
   fase M; retrigger, `chance`/`every` y silencios por probabilidad con
   su marca; intensidad por volumen (`@`).
2. ✅ **Dónde se ve**: panel propio, y en la ventana principal con el editor
   en la suya; desplazamiento o compresión si no cabe; en la paleta (F1)
   para mostrarla y ocultarla, y colores en `config.toml`.
3. ✅ **Rellenar desde la vista**: un cursor sobre un hueco y una acción que
   pone ahí un golpe de otra pista (a elegir), escrito en el texto Lua
   como en el tracker editable (un paso de deshacer, solo ese token). Lo
   generado, los instrumentos y un texto sin cargar no se editan, y la
   línea de estado dice por qué.
4. ✅ **Sugerencias de relleno** (solo texto, a petición desde la paleta,
   nunca automático): hasta 4 huecos y qué corte de qué pista los
   rellenaría, con el criterio documentado (el análisis de choques, si
   lo hay).

## Fase U: panel de dispositivos ✅

Hechas las cuatro partes. Pedida por el usuario: la salida de audio y los
puertos MIDI, vistos y cambiados en caliente, con el panel en su ventana
como el editor. Detalle y decisiones en «Fase U» de
[docs/ESTADO.md](ESTADO.md); el uso, en «Dispositivos: audio y MIDI» de
[docs/GUIA.md](GUIA.md).

Reglas de siempre: hilo de audio sin reservas, mutex ni E/S (`no_alloc.rs`
ampliado); `golden.rs` idéntico; portable (x86_64 y ARM64); la feature
`midi` sigue siendo opcional; versión nueva del protocolo del socket.

1. ✅ **Lógica de dispositivos** (sin interfaz): listar audio de salida
   (nombre, canales, frecuencias, predeterminado) y puertos MIDI; cambiar
   en caliente (el audio, al instante con un fundido de 5 ms y sin perder
   la canción ni el compás; el MIDI, sin tocar el audio); si un
   dispositivo se va, el anterior, el predeterminado o la salida nula, con
   aviso; refrescar a petición; la latencia medida mueve el resaltado.
2. ✅ **Persistencia**: `[dispositivos]` en `config.toml` por nombre;
   `--audio-device`, `--midi-in`, `--midi-out` y `--list-devices`.
3. ✅ **Panel**: en la principal desde la paleta y en su ventana
   (`tui --window-devices`, socket propio, protocolo 4), con el indicador
   de actividad MIDI y vuelta a la principal si la terminal no se lanza.
4. ✅ **Documentación**: la guía (también PipeWire, auriculares y
   Bluetooth), el tutorial y las tablas de la paleta y la configuración.

Queda por comprobar con dispositivos reales (ver «Sin verificar» en
ESTADO): PipeWire, auriculares USB y Bluetooth, un controlador MIDI.

## Fase V: afinación, mandos y congelar ✅

Hechas las seis. Pedida por el usuario: seis funciones, un commit por función (o por parte
si es grande). Detalle y decisiones en «Fase V» de
[docs/ESTADO.md](ESTADO.md); el uso, en [docs/GUIA.md](GUIA.md) y un
recuadro en el tutorial donde encaja cada una.

Reglas de siempre: hilo de audio sin reservas, mutex ni E/S (`no_alloc.rs`
ampliado); `golden.rs` idéntico; cambios por lotes atómicos al compás;
error con la línea y sigue sonando lo anterior; portable (Rust puro);
registro único de la API; resaltado de la fase M y tracker compatibles;
versión nueva del protocolo si cambia.

1. ✅ **Cortes en el cruce por cero**: `zero_cross` en `slice` y
   `slice_grid` (ms máximos de desplazamiento), que vale también para
   `add`, `move` y los ajustes del proyecto; apagada por defecto.
2. ✅ **MIDI learn**: elegir un parámetro automatizable desde la paleta,
   mover un mando y queda asignado (rango y curva), en el proyecto y
   exportable a `config.toml`; lista para verlas, cambiarlas y borrarlas;
   el mando manda sobre `ramp`/`lfo` mientras se mueve.
3. ✅ **Tonalidad de un sample**: cromagrama y perfiles mayor/menor fuera
   del hilo de audio; un panel con las tres más probables y la confianza,
   desde la paleta y el explorador; usarla como raíz del instrumento.
4. ✅ **Tonalidad global**: `key()` y `transpose()`; `scale()`, `melody()` e
   instrumentos la usan por defecto; la detección la propone.
5. ✅ **Sidechain visual**: reducción de ganancia en tiempo real y su curva,
   y quién dispara a quién, publicadas con atómicos.
6. ✅ **Congelar pista**: render de una pista a un WAV del proyecto que la
   sustituye; reversible y en un paso de deshacer.

## Fase W: piano roll editable ✅

Hechas las seis partes. Pedida por el usuario: ver y editar las líneas
melódicas, los bajos y los patrones de cortes en una cuadrícula (tono en
vertical, tiempo en horizontal), y que cada cambio se escriba de vuelta en
el texto Lua. Detalle y decisiones en «Fase W» de
[docs/ESTADO.md](ESTADO.md); el uso, en «Piano roll» de
[docs/GUIA.md](GUIA.md) y un recuadro en el paso 9 del tutorial.

Reglas de siempre: hilo de audio sin reservas, mutex ni E/S (el motor no
cambia); `golden.rs` idéntico; cambios por lotes atómicos al compás; error
con la línea y sigue sonando lo anterior; portable (x86_64 y ARM64);
resaltado y tracker compatibles; versión nueva del protocolo.

1. ✅ **Vista de solo lectura**: notas (instrumentos, sintetizadores,
   `melody()`) o cortes con su etiqueta; duración, volumen, acordes, la
   escala de `key()` y lo de fuera; `:length(n)`, varias vueltas, las
   variaciones de `every`/`chance` con otro estilo y lo generado tal como
   sonará; el paso que se oye con la sincronía de la fase M; scroll,
   zoom (1/32 a 1/4, o automático) y ajuste a la tesitura; medias celdas y
   cuadrantes.
2. ✅ **Edición con teclado**: insertar, borrar, semitono, octava,
   duración, mover, volumen, duplicar un rango y transponer una
   selección, escrito en los tokens (un paso de deshacer, al compás);
   rejilla configurable; lo que no se puede reescribir de forma segura
   dice por qué.
3. ✅ **Ratón**: clic, arrastrar (mover o alargar), rueda, Ctrl y rueda;
   nunca suena.
4. ✅ **Preescucha**: Espacio (y, a elegir, al insertar con el teclado); el
   pánico la corta.
5. ✅ **Dónde se ve**: panel en la principal (paleta) y en su ventana
   (`tui --window-roll`, `[roll] terminal`, socket propio, protocolo 6),
   sincronizado con el editor esté donde esté.
6. ✅ **Configuración**: `[roll]`, `[roll.teclas]` y los colores `roll_*`;
   acciones en la paleta y en `[teclas]`.

Queda por comprobar en una terminal de verdad (ver «Sin verificar» en
ESTADO): el ratón (arrastres, Ctrl y la rueda) y la legibilidad de la
rejilla, sobre todo las medias celdas y los cuadrantes.

## Mejoras sueltas

Arreglos pequeños fuera de las fases, con las reglas de siempre. Detalle
en «Mejoras sueltas» de [docs/ESTADO.md](ESTADO.md).

1. ✅ **Pegado multilínea** (bracketed paste): ya estaba (pegar en el
   editor y la parte 1 de la fase L); verificado, sin cambios.
2. ✅ **Portapapeles del sistema**: copiar y cortar por OSC 52 y `wl-copy`;
   pegar con `wl-paste` o, si no, el interno.
3. ✅ **Tracker con sus 16 filas** sin desplazarse en cuanto caben dejando
   al sample lo mínimo; si no, como antes.
4. ✅ **Diagnóstico de `steps()` con `:length(n)`**: ya estaba; verificado
   con 12, 16 y 24, sin cambios.
5. ✅ **Fundido en el salto de los bucles de corte**: `crossfade` en
   `cortes:set` (10 ms por defecto; con 0, el salto seco de siempre).
6. ✅ **Ayuda del modo tocar** sin «Esc editor» en la principal con el
   editor en su ventana.
7. ✅ **Navegación del editor**: lo que ya daba el widget (palabras,
   línea, párrafos, páginas y selección con Shift), verificado, y
   Ctrl-Inicio/Ctrl-Fin al principio y al final del texto; ir a la
   línea N con Alt-G; buscar con Ctrl-F y F6/F7 siguiente y anterior.
8. ✅ **Tutorial «Tu primera canción»** ([docs/PRIMERA-CANCION.md](PRIMERA-CANCION.md),
   archivo aparte de la guía desde la separación de la documentación): una
   canción entera en trece pasos, para quien nunca ha usado el programa;
   un test sigue los pasos y carga cada estado del script.
9. ✅ **Arreglos tras el tutorial**: la guía ya no dice que `slice(1)` es
   el sample entero (es `slice_grid(1)`); las llaves en `melody()` dicen
   dónde valen; «1 compás» en singular; y `tui --edit` con una ruta que
   no existe es un error, salvo con `--new`.
10. ✅ **Grupos y macros**: `group(nombre, pistas)` suma varias pistas y
    las pasa juntas por su cadena de efectos, volumen, pan y envíos (4
    grupos, un nivel: no es el mezclador con buses de «fuera de
    alcance»); `macro(nombre, desde, hasta)` es un valor de 0 a 1 que
    siguen los parámetros en lugar de un número, y se mueve en vivo desde
    la paleta («Macros») o con un CC (`[midi] macros`).
11. ✅ **Cada ajuste de corte conserva su posición**: los ajustes del
    proyecto se aplican todos a la vez (antes, uno a uno en el orden en
    que se tocaron, y uno que dependía de un vecino ya movido volvía a su
    sitio); mover uno con `,` `.` o el ratón se para en el vecino.
12. ✅ **Mover un corte no suena**: `,` `.` `<` `>`, arrastrar una marca
    y ← → ya no preescuchan; suena la tecla del corte, espacio y un clic
    sin arrastrar sobre el corte en la onda.
13. ✅ **Botón de pánico**: F12 corta al instante todas las voces (cortes,
    pads, notas, sintetizadores, granos, preescucha y colas de los efectos
    de corte) sin tocar el secuenciador; Shift-F12 además no deja sonar
    nada nuevo hasta volver a pulsarla. Límite de voces entre pistas
    (`[voces] limite`, 64 por defecto) que roba la más antigua.
14. ✅ **Edición de cortes: duraciones, el corte como instrumento y
    deformaciones** (pedida por el usuario; sigue la línea de los cortes,
    el pitch sin cambio de duración, los granos y los efectos por corte y
    por paso). Detalle en «Edición de cortes» de
    [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Variantes de duración**: `dur` (ms, figura `"1/8"` o
       `"2 compases"`) y `fit` (`"trim"`, `"stretch"`, `"loop"` con
       `loop_start`/`loop_end`) en `cortes:set` y en las llaves de un paso
       (`3{dur=1/8,fit=loop}`), sin copiar el audio.
    2. ✅ **El corte como instrumento**: `cortes:instrument(i, {...})`
       con la raíz de YIN y sus cents corregidos; `keep` para no cambiar
       la duración.
    3. ✅ **Deformaciones en tiempo real**: `bend`/`bend_time` (curva de
       tono dentro del golpe, con `ramp`/`lfo`) y `rev`, por corte y por
       paso; `stutter` no (ya están `r4` y `chance("stutter")`).
    4. ✅ **Deformaciones precalculadas**: `warp` y `smear` al cargar, con
       caché, en el patrón (entran al compás en su lote); `formant` por
       corte y por paso sobre el de siempre, en tiempo real.
    5. ✅ **Documentación**: snippets, cuatro recetas, tutorial en la guía
       y sus limitaciones.
15. ✅ **Lanes de automatización** (pedida por el usuario): una curva de
    puntos dibujable que lleva un parámetro a lo largo del progreso de la
    pista, con su propia duración. Detalle en «Lanes de automatización» de
    [docs/ESTADO.md](ESTADO.md).
    0. ✅ **Contexto de evaluación de las curvas** (`CurveEnv`): las curvas
       miran las macros (y luego las lanes) por referencia.
    1. ✅ **Modelo y evaluación**: `engine::lane` (puntos con `linear`,
       `exp`, `smooth` y `step`, escala log, duración propia), la tabla
       fija del motor (32 lanes de 64 puntos) por el lote al compás y
       `Curve::Lane`.
    2. ✅ **Modos y reloj**: `loop`, `once` y `hold`, `offset`, prioridad
       con lo que ya había, sin deriva.
    3. ✅ **Lua**: `pista:auto`, `auto_clear`, `auto_list` y `lane()`.
    4. ✅ **Panel de solo lectura** con el cursor en vivo.
    4b. ✅ **Lectura en vivo del valor** en el mismo panel: número, barra y
       un punto sobre la curva.
    5. ✅ **Edición con el ratón** y sincronización con el código.
    6. ✅ **Grabación en vivo** («touch»): con un mando MIDI o el ratón,
       simplificada y escrita en el código.
    7. ✅ **Documentación**: tres recetas, dos snippets y el tutorial en la
       guía.
    8. ✅ **Valor en vivo visible**: tests de la publicación (sin tearing,
       puntos conocidos); el valor junto a cada parámetro automatizado en
       el panel de efectos, con su unidad y barra; guía.
16. ✅ **Visualizaciones** (pedida por el usuario, al estilo de Strudel):
    `punchcard`, `pianoroll`, `scope`, `spectrum`, `pitchwheel` y `spiral`
    por pista o del master, activables desde Lua. Detalle en
    «Visualizaciones» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Las muestras**: una cola lock-free por pista y otra del master,
       con su flag, por el lote al compás.
    2. ✅ **`punchcard` y `pianoroll`** desde el modelo del piano roll.
    3. ✅ **`scope`** con disparo por cruce por cero y Braille.
    4. ✅ **`spectrum`** con FFT.
    5. ✅ **Registro, ayuda y guía.**
    6. ✅ **`pitchwheel`, `spiral` y degradación a ASCII** (y el refresco
       configurable).
    7. ✅ **Inline y en la ventana del editor** (opcional): `inline = true`
       y las visualizaciones dibujadas por la principal (protocolo 7).
    8. ✅ **Recetas, tutorial y documentación.**
17. ✅ **Guía y tutorial al día** (pedida por el usuario): los límites de
    cada novedad en la guía (sintetizadores, edición de cortes, lanes con
    quién manda sobre ellas, grupos, macros, visualizaciones, dónde sirve
    el ratón) y el tutorial con un bajo `sh101`, una lane del filtro y la
    caja del break tocada como melodía. Detalle en «Guía y tutorial al
    día» de [docs/ESTADO.md](ESTADO.md).
18. ✅ **El ratón en el tracker, la vista de ocupación y el mezclador**
    (pedida por el usuario): elegir pista, mute y solo, y abrir y mover
    los cursores de edición y de relleno con un clic. Detalle en «El ratón
    en el tracker, la ocupación y el mezclador» de
    [docs/ESTADO.md](ESTADO.md).
19. ✅ **Rediseño de la interfaz** (pedida por el usuario, con una
    referencia externa de la que solo se toman ideas): disposición por
    tamaños (pequeña, mediana, ancha y diminuta) con cabecera, regla,
    pestañas y la referencia de teclas; barra de menús (F10); foco entre
    paneles (Alt-1…9) con su borde; scope y espectro del master sin
    pedirlos en Lua; ASCII de verdad sin Unicode; y que un fallo del dibujo
    nunca pare el audio. Diseño en [docs/DISENO-TUI.md](DISENO-TUI.md);
    detalle en «Rediseño de la interfaz» de [docs/ESTADO.md](ESTADO.md).
20. ✅ **Explorador y editor abajo** (pedida por el usuario, continuación
    del rediseño): explorador de archivos a la izquierda (árbol perezoso,
    abrir scripts, proyectos y samples, crear, renombrar y borrar), el
    editor abajo con su alto, maximizado y flotante dentro de la ventana,
    la onda de los samples con puntos Braille, el espectro del master en
    su panel (relleno, línea, barras o espectrograma), submenús y el
    orden de lo que se quita al achicar. Falta el popup de una tecla líder
    («which-key»). Diseño en la sección 12 de
    [docs/DISENO-TUI.md](DISENO-TUI.md); detalle en «Explorador y editor
    abajo» de [docs/ESTADO.md](ESTADO.md).
21. ✅ **Consumo de la interfaz, en x86_64 y en ARM64** (pedida por el
    usuario; sigue la optimización de «Consumo de la interfaz»): medición
    reproducible por hilo y de los bytes a la terminal
    (`scripts/medir-consumo.py`, con escenarios, tamaños, `--config` y
    `--teclas`), banco del cuadro (`tests::consumo`) y comparación bit a
    bit del audio entre dos binarios (`scripts/comparar-audio.sh`, porque
    golden.rs solo corre en x86_64). El scope y el espectro del master
    apagados hasta pedirlos (Alt-M, menú Ver, paleta o su foco), como
    pestañas del dock con su propio refresco (`[interfaz] visuales_hz`,
    15); las de Lua, como estaban. Arreglados en ARM64 los coeficientes
    del diezmado leídos de un `LazyLock` en cada muestra, los avisos de la
    notación recalculados en cada cuadro, la copia del historial del
    master para el scope y el RMS, y la biblioteca de bloques releída dos
    veces por segundo. Y un modo de bajo consumo opcional (`[interfaz]
    bajo_consumo`), que baja el refresco y el de las visualizaciones.
    Falta: medir el emulador de terminal y la batería, probar con
    `--allow-audio` (los xruns de la salida real) y, si se quiere, abrir
    las visualizaciones en una ventana aparte (diseño y coste en
    «Consumo de la interfaz» de [docs/ESTADO.md](ESTADO.md)).
22. ✅ **Seguridad del script y del guardado** (de la auditoría,
    [docs/AUDITORIA.md](AUDITORIA.md)): un script que se desboca ya no
    tumba el programa: límite de memoria del intérprete (256 MB) y de
    tiempo (2 s, comprobado cada 1000 instrucciones), configurables en
    `[script]`, con el error y su línea en el editor y lo anterior
    sonando. Y guardar nunca deja un archivo a medias: el script, el
    proyecto, los bloques, las ranuras, la configuración, el historial y
    las exportaciones se escriben a un temporal en la misma carpeta y se
    renombran (`script::atomic`). Detalle en «Límites del script» y
    «Guardado atómico» de [docs/ESTADO.md](ESTADO.md).
23. ✅ **Arreglos de la segunda auditoría** ([docs/AUDITORIA-2.md](AUDITORIA-2.md)):
    15 de sus 17 hallazgos, cada uno con su commit y un test que falla sin
    el arreglo. Ningún pánico en la carga mata el programa (un script con
    secciones sin `arrange()`, un fallo interno: error en el editor y sigue
    sonando lo anterior); los samples con NaN o infinitos se sanean al
    cargar y, si algo no finito llega a la mezcla, el motor lo pone a cero
    y calla esa pista en vez de quedarse mudo; el límite de tiempo de Lua ya
    no se rodea (`pcall`, `__gc`, patrones de `string`, y un vigilante para
    lo demás); quitar la última lane ya no libera memoria en el callback;
    los patrones enormes se rechazan antes de partirlos; cortes iguales con
    el sample bajo; render a trozos de hasta dos horas en 16, 24 o 32 bits;
    samples en FLAC, MP3, OGG y AIFF; y huellas nuevas en `golden.rs`. Falta:
    N12 (cargar un sample muy largo congela la interfaz: va con la
    partición de `App`, M5) y N15 (va con M2). Detalle en «Arreglos de la
    segunda auditoría» de [docs/ESTADO.md](ESTADO.md).
24. ✅ **Cortes independientes y guardar su edición** (pedida por el
    usuario; continuación de la edición de cortes con el ratón). Detalle
    en «Cortes independientes y guardar su edición» de
    [docs/ESTADO.md](ESTADO.md).
    1. ✅ **El fallo del guardado**: lo editado en la onda iba solo al
       `.sampler` (y solo con un proyecto abierto); ahora se escribe en la
       llamada `slice(...)` del código y se guarda con Ctrl-S.
    2. ✅ **Modelo y motor**: cada corte con su inicio y su final
       (`Slices::from_ranges`), huecos y solapes; lo de siempre suena igual.
    3. ✅ **Ratón y teclado**: bordes, cuerpo y, con Alt o Ctrl, la marca
       compartida; `b` para las teclas; huecos y solapes a la vista.
    4. ✅ **API de Lua**: `slice({ {inicio, fin}, ... })`, `move(i, ms,
       fin)` y `range(i)`.
    5. ✅ **Documentación**.
25. ✅ **La ventana aparte del editor abre el mismo proyecto, con su
    progreso** (fallo encontrado por el usuario; continuación de la ventana
    del editor). Detalle en «La ventana aparte del editor abre el mismo
    proyecto» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Ruta completa**: la principal lanza las ventanas aparte (editor,
       dispositivos, piano roll) con la ruta canónica; la ventana no abre
       la plantilla ni otro archivo si no existe, y lo dice.
    2. ✅ **Un solo texto**: el editor no manda nada hasta el saludo de la
       principal, no pisa lo que ella tenga sin guardar y no se une a la
       principal de otro script.
    3. ✅ **Documentación**.
26. ✅ **Explorador de samples y samples del proyecto** (pedida por el
    usuario). Detalle en «Explorador de samples y samples del proyecto» de
    [docs/ESTADO.md](ESTADO.md).
    1. ✅ **El árbol vacío**: con un script abierto por su nombre a secas
       se leía la carpeta `""`; ahora la completa. Lo que no se carga sale
       atenuado con su nota; errores y carpetas vacías, con la ruta.
    2. ✅ **Raíces**: `samples/` del proyecto, la global (`[samples]
       carpeta`) y la del script, con su nombre.
    3. ✅ **Dónde busca `sample()`**: la carpeta de antes, el script,
       `samples/` y la global; lo que falta suena en silencio con aviso.
    4. ✅ **Añadir y recoger**: copiar a `samples/` (atómico, en un hilo,
       sin sobrescribir), referenciar, marcar, carpetas, arrastrar, y
       recoger los samples de fuera de un script de antes.
    5. ✅ **Documentación**.
27. ✅ **Arrastrar un corte no quedaba fijado** (fallo encontrado por el
    usuario en ARM64; continuación de los cortes independientes). Detalle
    en «Arrastrar un corte no quedaba fijado» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **El final del sample**: escrito con los decimales justos podía
       pasar unas milésimas del largo en ms y el código reescrito no
       cargaba; ahora se comprueba en frames.
    2. ✅ **El aviso a la vista**: lo que no se fija o no se guarda se queda
       en el borde del panel del sample hasta el siguiente cambio que se
       fija o la siguiente carga.
    3. ✅ **El ratón real**: comprobado en una PTY con secuencias SGR
       (modos, orden de Down, Drag y Up, soltar fuera, modificadores).
28. ✅ **Editor: rueda, linter y mejoras ligeras** (pedida por el usuario;
    una sola implementación para el editor integrado, el de su ventana y
    el flotante). Detalle en «Editor: rueda, linter y mejoras ligeras» de
    [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Rueda y barras**: la rueda (vertical, horizontal y Shift y la
       rueda) desplaza una vista libre sin mover el cursor, a pasos
       configurables y más finos en las ráfagas del touchpad; la siguiente
       tecla vuelve al cursor con `margen`; desplazamiento horizontal de
       verdad; barras finas opcionales que se arrastran.
    2. ✅ **Linter**: sintaxis sin ejecutar (intérprete desechable, sin
       bibliotecas, solo texto, con el límite de memoria) y uso de la API
       contra el registro, solo con literales y sin falsos positivos en la
       guía, el tutorial y las recetas; tres gravedades; tras una pausa,
       en un hilo, con huella del texto; margen, subrayado, línea ⓘ,
       cabecera, Alt-J/Alt-K, `]d` `[d` y Ctrl-G.
    3. ✅ **Mejoras ligeras** (comentar y el resaltado de la búsqueda ya
       estaban):
       1. ✅ **La pareja del paréntesis** resaltada (`pareja`).
       2. ✅ **Cierre de pares** y comillas (`cerrar_pares`, apagado).
       3. ✅ **Guías de sangría** (`guias`, apagadas).
       4. ✅ **Números de línea relativos** (`numeros_relativos`, apagados).
29. ✅ **Onda en barras y espectro estéreo en su ventana** (pedida por el
    usuario; continuación de las visualizaciones del master y de las
    ventanas aparte). Detalle en «Onda en barras y espectro estéreo en su
    ventana» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **La onda del sample en barras**: sin el modo de puntos ni
       `[interfaz] onda` (una configuración antigua avisa y sigue).
    2. ✅ **Cola estéreo del master** en el motor: fija, tras el limitador,
       encendida con un atómico solo con la ventana abierta.
    3. ✅ **Cálculo y protocolo**: FFT por canal y paneo por banda en la
       principal, a `visuales_hz`; cuadros reducidos por su propio socket,
       que se tiran si la ventana se retrasa.
    4. ✅ **Ventana y menú**: Ventanas › «Espectro», `tui --window-spectrum`,
       modos campo y espejo (`[interfaz] espectro_modo`), ASCII y tamaños.
    5. ✅ **Documentación**.
30. ✅ **Línea del compás** (pedida por el usuario; continuación del
    rediseño): la regla de 16 cuadros bajo la cabecera pasa a ser una
    línea que crece a lo largo del compás que se oye (con el compás de la
    canción), suave entre bloques del motor y con marcas opcionales.
    Detalle en «Línea del compás» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Widget y geometría** (`tui/src/bar_line.rs`), colores
       `regla`/`regla_vacia` y `[interfaz] regla_marcas`/`regla_subcelda`.
    2. ✅ **En la pantalla**: la regla de la principal (el único sitio que
       la dibujaba), con la línea de tiempo detrás.
    3. ✅ **Documentación**.
31. **Ajustar números con el ratón** (pedida por el usuario; continuación
    del editor): Ctrl y la rueda (en el touchpad, Ctrl y dos dedos) sobre
    un número del código lo cambia, con el rango del registro si es un
    parámetro; al dejar de deslizar se queda y se carga. Detalle en
    «Ajustar números con el ratón» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Ctrl y la rueda sobre un número**: el literal bajo el puntero
       (`script::lint::number_at`), rango, unidad, escala y entero del
       registro (`api::numeric`), un gesto que es un paso de deshacer y
       acaba tras una pausa o con otro evento, Esc cancela, la cola de la
       inercia, el límite de ritmo, Ctrl y arrastrar, Alt-A/Alt-X (Ctrl-A
       y Ctrl-X en vim), el resaltado y la línea con el fader, y la
       ventana aparte del editor.
    2. ✅ **Que suene mientras se ajusta**: una ranura de gesto en el motor
       (entra ya, se retira con el lote de la carga al compás), los sitios
       de lo que se mueve en vivo al evaluar (`script::live`) y solo lo
       seguro suena ya; el resto, en el compás siguiente, diciendo por qué.
    3. **Fader en línea** (`slider()`), opcional: sin hacer, descrito en
       «Fader en línea» de [docs/ESTADO.md](ESTADO.md) (primero, afinar el
       gesto con el touchpad en el Asahi).
    4. ✅ **Ajuste en vivo** (continuación pedida por el usuario): que el
       sonido cambie mientras se ajusta, no al compás. Inventario en
       [docs/AJUSTE-VIVO-ESTADO.md](AJUSTE-VIVO-ESTADO.md), detalle en
       «Ajuste en vivo» de [docs/ESTADO.md](ESTADO.md).
       1. ✅ Inventario y decisión (evaluación en sombra, con los sitios
          seguros de respaldo).
       2. ✅ Canal en vivo: 8 ranuras de gesto, cola que junta los valores,
          fundido al retirarse, lanes y patrones «ya»; `no_alloc.rs`.
       3. ✅ Evaluación en sombra y diferencia (`script::shadow`).
       4. ✅ Coherencia al acabar, cancelar, guardar y recargar.
       5. ✅ Interfaz: indicador y ventana aparte del editor (protocolo 9).
       6. ✅ Documentación, consumo (`ajuste-pesado`) y latencia.
       Sin hacer: los grupos y los mod sets en vivo (entran al compás).
32. ✅ **Solapes de frecuencia y sidechain** (pedida por el usuario;
    continuación del análisis de choques y del EQ dinámico): ver en vivo
    dónde se pisan dos pistas y atenuarlo con sidechain entre pistas.
    Inventario en [docs/SIDECHAIN-ESTADO.md](SIDECHAIN-ESTADO.md); detalle
    en «Solapes de frecuencia y sidechain» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Ver los solapes**: matriz pista × banda en vivo en la pestaña
       «choques», choques agrupados por rangos y por gravedad, lo mismo en
       `--analyze-masking`; coste cero con el panel cerrado.
    2. ✅ **Sidechain entre pistas**: `pista:sidechain(origen, {...})`, por
       patrón y por audio, la pista entera o sus graves (`band`), `tap`
       antes o después del volumen.
    3. ✅ **Sugerencias**: sidechain o recorte de EQ por choque, insertados
       con una tecla.
    4. ✅ **Documentación**.
33. ✅ **Flanger, phaser y formant por corte** (pedida por el usuario):
    efectos de modulación y el formante de un corte, por paso y en la
    pista. Inventario en [docs/EFECTOS-ESTADO.md](EFECTOS-ESTADO.md);
    detalle en «Flanger, phaser y formant por corte» de
    [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Flanger**: línea con realimentación y Hermite, LFO con `rate`
       o `sync` en fase con la canción, en la pista y el grupo.
    2. ✅ **Phaser**: de 2 a 12 paso-todos, también por corte y por paso.
    3. ✅ **Automatizable** con lanes, macros, mandos y el ratón; medido
       por voz (el flanger y el chorus no van por voz).
    4. ✅ **Formant**: ya existía por corte y por paso; la pista sigue ahora
       la misma regla (también en golpes sin pitch).
    5. ✅ **Chorus** (opcional), con la línea del flanger.
34. ✅ **Arpegiador** (pedido por el usuario): `arp(notas, {...})`, una
    función de Lua que convierte un acorde en un patrón de `melody` al
    cargar el script, pura y determinista (sin azar salvo `modo = "azar"`
    con `semilla`), sin tocar el motor. Detalle y decisiones en
    «Arpegiador» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Modelo**: notas con octava leídas con el lector de `melody`.
    2. ✅ **Modos**: `sube`, `baja`, `sube_baja`, `baja_sube` (y `_sin`),
       `orden`, `converge`, `diverge` y `azar`; octavas por ciclo o por
       nota; `unicas`.
    3. ✅ **Ritmo y gate**: `div` sobre la rejilla de semicorcheas, `gate`
       en pasos o `"legato"`, `swing` como `pista:swing`, `acento`,
       `silencios`, `inicio`, `por_paso` y `largo`.
    4. ✅ **Registro, validación y errores** con la línea.
    5. ✅ **Integración**: `melody` lo acepta en todas las pistas con notas.
    6. ✅ **Guía y recetas**.
    7. ⏳ **En vivo por MIDI**: sin hacer (toca el motor de forma no
       trivial); diseño y coste en «Arpegiador» de [docs/ESTADO.md](ESTADO.md).
35. ✅ **Resaltado de sintaxis** (pedido por el usuario; continuación del
    editor): el código del editor coloreado según una paleta. Detalle y
    decisiones en «Resaltado de sintaxis» de [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Lexer de Lua** por líneas con estado, tolerante y acotado, con
       la API y los parámetros del registro.
    2. ✅ **Clases y paleta**: `oscura`, `clara` y `contraste` en
       `[editor] paleta`, colores sueltos en `[colores.sintaxis]`,
       contraste WCAG comprobado.
    3. ✅ **Notación** dentro de las cadenas de `steps`/`melody`, con el
       lector de la carga.
    4. ✅ **Capas, vim y degradación**: cursor, selección y búsqueda encima;
       truecolor, 256 y 16 colores; `NO_COLOR` y ASCII sin colores.
    5. ✅ **Caché incremental**: solo se lee lo que cambia y lo que se ve.
    6. ✅ **Ventana aparte**: el mismo resaltador con su propia paleta.
    7. ✅ **Documentación**: guía con las clases, las paletas y un ejemplo.
36. ✅ **Onda en puntos otra vez y paletas Catppuccin** (pedido por el
    usuario; continuación de la onda y del resaltado de sintaxis). Detalle
    en «Onda en puntos otra vez y paletas Catppuccin» de
    [docs/ESTADO.md](ESTADO.md).
    1. ✅ **Inventario** de la onda y de las paletas.
    2. ✅ **La onda en puntos Braille** por defecto, con lo construido
       después en las barras; `[interfaz] onda = "puntos" | "barras"`,
       las barras con `bajo_consumo` si no se fija; caché por resumen y
       tamaño.
    3. ✅ **Paletas `catppuccin-latte` y `catppuccin-frappe`** con los
       colores oficiales en un solo sitio, los colores del editor, el
       fondo en todo el editor (`[editor] fondo`) y las capas; contraste
       medido (Latte no llega a 4,5:1 con sus hex oficiales: excepciones
       documentadas).
    4. ✅ **Cambio de paleta en caliente** y la ventana aparte.
    5. ✅ **Documentación**.
37. ✅ **Temas globales** (pedido por el usuario; continuación del
    rediseño y de las paletas). darkvoid por defecto, `sampler` con el
    aspecto de antes y Catppuccin Latte y Frappé, en toda la interfaz y en
    las ventanas aparte. Detalle en «Temas globales» de
    [docs/ESTADO.md](ESTADO.md); uso y receta en [docs/TEMAS.md](TEMAS.md).
    1. ✅ **Análisis de darkvoid** y mapeo a roles ([TEMAS-ESTADO.md](TEMAS-ESTADO.md)).
    2. ✅ **Modelo de roles** y colores sin escribir a mano (`sampler` idéntico).
    3. ✅ **darkvoid, `[tema]` y el selector** (Ver › Tema, guardado en `config.toml`).
    4. ✅ **El editor sigue al tema** y lo de antes sigue valiendo.
    5. ✅ **Catppuccin** como temas completos.
    6. ✅ **Ventanas aparte** con el tema y cambio en caliente.
    7. ✅ **Visualizaciones, medidores y pistas** con sus roles.
    8. ✅ **Contraste y degradación**, medidos por tema y rol.
    9. ✅ **Documentación** y consumo.
