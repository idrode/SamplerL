# Ajuste de números en vivo: inventario

Inventario previo a la continuación «que el sonido cambie en tiempo real
mientras se ajusta un número con el ratón» (sin fase propia). Describe lo
que había al empezar (commit `f5b1e9f`), lo que se reutiliza y la decisión
sobre cómo saber qué parámetro mueve un literal. El detalle de lo que se
hizo después está en «Ajuste en vivo» de [ESTADO.md](ESTADO.md).

## 1. Lo que hizo la tanda anterior

### Qué literales se identifican y cómo

- **El literal bajo el puntero**: `script::lint::number_at(texto, fila,
  columna)`, sobre el léxico tolerante del linter. Da el texto del número,
  su sitio (`lint::Place`: la llamada, si es método, su primera cadena, la
  clave de la tabla, el argumento, si es el valor entero o parte de una
  expresión y la fila donde empieza la llamada) y el parámetro del registro
  si se sabe seguro (una clave de una tabla de `api::call_table` o el
  argumento de `:gain`, `:pan`, `:pitch`, `:formant`, `:swing` y el
  segundo de `:send`).
- **El rango, la unidad y la escala**: `script::api::numeric(param)`, leído
  del texto `valid` y de la descripción del registro.
- **El parámetro del motor**: `script::live::resolve`. Al evaluar, cada
  `:fx(nombre, {...})`, `:gain`, `:pan`, `:send` de una pista y cada tabla
  de `synth`, `sh101` y `subharm` anota un sitio (`LiveSite`: la fila que da
  Lua, la función, su primera cadena, la pista y los números que recibió),
  solo en el trozo principal y sin secciones ni variantes. `resolve` exige
  un solo sitio con esa fila, función y primera cadena, una sola pista, que
  el valor recibido sea el del literal, que sea el último que escribe ese
  volumen, pan o envío, y que el parámetro sea continuo (`learn::learnable`)
  y sin curva (`learn::target`).

### Qué suena hoy en vivo y qué al compás

- **En vivo** (solo si `resolve` dice que sí, y solo en la ventana
  principal con el texto cargado): un número **escrito tal cual** como valor
  de un parámetro continuo de un efecto de pista (`:fx`), de `:gain`,
  `:pan`, `:send` o de las tablas de `synth`, `sh101` y `subharm`.
- **Al compás siguiente**, todo lo demás: un valor calculado (`base * 2`),
  una variable, un número dentro de una función o un bucle, los de `kick`
  y `fm` (no anotan sitio), los buses (`bus()`), las macros
  (`macro_init`), los puntos de las lanes, los parámetros por golpe
  (`:pitch`, `:formant`, la forma de los cortes, los valores por paso),
  `bpm`, todo lo estructural, una canción con secciones o variantes, y
  todo en la ventana aparte del editor.
- **Un solo gesto en el motor**: si empieza otro gesto sobre otro
  parámetro antes de que entre el compás de la carga del anterior, ese no
  suena en vivo.

### Latencia medida

Del motor (test `the_gesture_reaches_a_new_value_in_tens_of_milliseconds`,
trozos de 128 frames a 48 kHz): **10,7 ms** en entrar y **34,7 ms** en
llegar al 90 % de un cambio. Con la interfaz (un valor cada 33 ms como
mucho), un bloque de 256 frames y el quantum de PipeWire (1024, 21 ms):
**unos 40 ms** el primer cambio y **de 60 a 95 ms** al 90 % de los
siguientes. La parte de la tarjeta no está medida (Claude Code no abre el
audio).

## 2. El lote atómico al compás

- `engine::Batch` junta tempo, rampa, compás, buses, grupos, macros, tabla
  de mandos, retirada del gesto, lanes, mod sets, visualizaciones, arreglo
  y patrones. `Controller::apply` lo valida entero, comprueba que cabe en
  la cola y lo manda entre `BeginBatch` y `CommitBatch`: o entra todo o
  nada.
- En el hilo de audio, lo que llega con el lote abierto va a `staged`; el
  `CommitBatch` lo pasa a `pending`, y `Engine::step` lo aplica en el paso
  0 del compás siguiente (`put_pattern` conserva el estado de cada efecto
  del mismo tipo: `FxState::update`). Lo viejo vuelve por la cola de basura.
- La cola de órdenes es `rtrb` (un productor, un consumidor, capacidad
  fija); nada de esto reserva en el callback (`engine/tests/no_alloc.rs`).

## 3. El camino en vivo: mandos MIDI, macros y gesto

- **Mandos** (`engine::knob`): la tabla de 16 mandos entra con el lote;
  `Controller::move_knob(i, valor)` manda `Command::MoveKnob` por la cola y
  entra ya. `KnobState::advance` (una vez por bloque) sigue el valor con un
  polo de 30 ms (`KNOB_SMOOTHING_SECONDS`), el mando entra en 30 ms
  (`TAKEOVER_SECONDS`) y da un `KnobLive` que cada parámetro mira encima de
  su valor fijo o de su curva (`KnobLive::apply`): efectos de pista
  (`modulate_chain`), volumen, pan y envíos, buses y sintetizadores.
  Después, el parámetro tiene su suavizado de siempre: un polo de 5 ms
  (`GAIN_SMOOTHING_SECONDS`) cada 32 frames (`MOD_BLOCK`). Sobre una curva,
  el mando suelta tras 1,5 s quieto; sobre un valor fijo se queda.
- **Macros**: `Controller::set_macro(i, valor)` entra ya; lo que la sigue
  es una curva (`Curve::Macro`), con el suavizado del parámetro (~5 ms).
- **El gesto**: una ranura más tras los 16 mandos (`knob::GESTURE`),
  fuera de la tabla: `Controller::gesture(Some(mapa), valor)` pone destino
  y valor ya (polo de 15 ms, entrada en 10 ms), manda sobre un mando del
  mismo parámetro y se queda donde se deja; `Batch::release_gesture` lo
  retira en el compás en que entra el lote con el texto nuevo, y
  `gesture(None, _)` lo quita ya (con el salto amortiguado solo por los
  5 ms del parámetro). **Es lo que se reutiliza**: no hay otro camino en
  vivo.

## 4. La recarga y la comprobación posterior

- `ScriptHost::load` evalúa (`eval`: un hilo `lua` con una copia de lo que
  usa la evaluación, con las cachés de samples como `Arc`, vigilado; con
  los límites de `[script]`: 256 MB y 2 s), monta el lote
  (`song_batch`) y lo manda. Si falla, no se manda nada, sigue sonando lo
  anterior y el error sale en el editor.
- Las ediciones que escriben en el código desde un panel (tracker, piano
  roll, ocupación, lanes, cortes) se comprueban al releer: el texto
  reescrito se evalúa y, si no dice lo mismo que suena, se deshace y se
  avisa. El gesto de los números no lo necesita: solo cambia un literal y
  la carga normal dice si vale.
- Al acabar el gesto: el último valor al motor, `release_gesture()` y la
  carga normal; si la carga falla o no llega, el gesto se quita ya.

## 5. Qué parámetros del registro son escalares

El registro (`script/src/api.rs`) ya dice cómo se mueve cada parámetro
(`api::Auto`), y eso es exactamente la clasificación que hace falta:

| `Auto` | qué significa en el motor | cuántos (efectos aparte) |
| --- | --- | --- |
| `Smooth` (continuo) | el motor lo evalúa cada 32 frames y lo suaviza: un valor nuevo se puede mandar ya | sintetizadores 67, buses 5, pista 3 (`gain`, `pan`, `send`), mod 8, y los de los efectos |
| `PerHit` (por golpe) | cada golpe lo lee al nacer | sintetizadores 4, corte 8 (`attack`, `release`, `pan`, `length`, `crossfade`, `bend`, `bend_time`, `formant`), pista 2 (`pitch`, `formant`) |
| `PerGrain` | cada grano lo lee al nacer | granos 7 |
| `No` | no admite curvas: discreto o estructural | sintetizadores 82 (`wave`, `voices`, `algoritmo`, `ratio`, ADSR del FM...), corte 8, sample 4, instrumento 7, lanes 6, arpegiador 14, mod 32, buses 1 (`time`) |

Además de los del registro, son **valores sin estructura**: los números
de los pasos (`3{lp=800}`, `3~800`, la ganancia y el pitch de cada golpe),
los puntos de las lanes (valor y posición) y el valor de partida de una
macro (`macro_init`). Son **estructura**: los pasos y patrones, los
cortes y sus límites, qué pistas, efectos o lanes hay y de qué tipo, las
longitudes y divisiones, las secciones, `bpm` (el tempo entra al compás en
el motor: cambiarlo a mitad de compás movería la rejilla) y todo lo
marcado `No`.

## 6. Decisión: A con B de respaldo

Medido (release, x86_64): **evaluar una receta cuesta de 0,3 a 1,7 ms**
(las 36 recetas de `scripts/ejemplos/`; la más pesada,
`03-ghost-notes.lua`, 1,65 ms). A 30 evaluaciones por segundo son menos de 5 puntos de
un núcleo en el peor caso, en un hilo aparte y solo durante el gesto.

| | A: evaluación en sombra y diferencia | B: sitios anotados (lo de antes) |
| --- | --- | --- |
| fiabilidad | compara lo que sale de verdad con lo que suena; no interpreta el texto | exige un sitio, una pista y el mismo valor: nunca se equivoca, pero dice «no» a menudo |
| coste | una evaluación por paso (≤ 2 ms en un hilo aparte) | nada al moverse |
| cubre | variables, valores calculados, bucles, funciones, varios parámetros a la vez, `kick`, `fm`, buses, macros, lanes y lo de por golpe | solo un literal escrito tal cual en una llamada de un efecto, mezcla o sintetizador |
| no cubre | scripts que no dan lo mismo dos veces (azar sin semilla) | todo lo demás |

**Elegida A**, porque no adivina: un cambio suena en vivo solo si lo que
sale de evaluar el texto nuevo difiere de lo que suena en valores
escalares de parámetros que ya existen. **B queda de respaldo** en el
único caso en que A no puede decidir y B sí sabe seguro: un script no
determinista (la comprobación inicial de A falla) en el que el literal va
tal cual a un parámetro continuo.

## Resultado

Hecho: ver «Ajuste en vivo» en [ESTADO.md](ESTADO.md) (cobertura de las
recetas, latencia, consumo, tests) y la tabla de «Cuándo se oye» en
[GUIA.md](GUIA.md).
