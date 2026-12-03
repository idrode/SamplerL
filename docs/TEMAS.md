# Temas

Un tema cambia los colores de todo el programa: la ventana principal
(cabecera, bordes y foco, menús, tracker, mezclador y medidores, la onda del
sample, efectos, pestañas, lanes, ocupación y choques, la línea del compás,
la línea de secciones, la ayuda y el explorador), el editor (integrado,
flotante y en su ventana), las ventanas del piano roll, del espectro y de los
dispositivos, y las visualizaciones (scope, espectro y ruedas). El análisis
de darkvoid, el inventario de colores de antes y las decisiones están en
[TEMAS-ESTADO.md](TEMAS-ESTADO.md); el detalle de la implementación, en
«Temas globales» de [ESTADO.md](ESTADO.md).

## Los temas

| Tema | Tipo | Qué es |
| --- | --- | --- |
| `darkvoid` | oscuro | el de por defecto: grises casi monocromos sobre `#1c1c1c` con un verde neón (`#1bfd9c`) de acento y lima (`#bdfe58`) de segundo acento |
| `sampler` | el de la terminal | el aspecto de siempre: los colores con nombre de la terminal, sin pintar fondo |
| `catppuccin-latte` | claro | Catppuccin Latte con sus colores oficiales sobre `#eff1f5` |
| `catppuccin-frappe` | oscuro | Catppuccin Frappé con sus colores oficiales sobre `#303446` |

## Elegir el tema

- **En vivo**: Ver › «Tema» (o «Tema» en la paleta F1; sin tecla por
  defecto, se le puede dar una en `[teclas] tema`). La lista enseña cada
  tema al moverse por ella (todo el programa cambia al momento, también las
  ventanas aparte), Enter lo deja y lo guarda en `config.toml`, Esc vuelve
  al de antes sin guardar nada.
- **En `config.toml`**:

```toml
[tema]
nombre = "darkvoid"   # darkvoid, sampler, catppuccin-latte, catppuccin-frappe
fondo = "tema"        # "tema" pinta el fondo del tema; "terminal" deja el suyo
realce = false        # aproximación del brillo de darkvoid (ver abajo)
negrita = true        # false: ningún rol ni clase en negrita
cursiva = true
subrayado = true
```

Sin `[tema]`, el tema es `darkvoid`. Un nombre que no existe se avisa y se
queda el de por defecto.

### Guardar el tema

Enter en el selector reescribe **solo** la línea `nombre` de `[tema]` en
`config.toml`, conservando los comentarios y el resto del archivo (si no hay
sección `[tema]`, se añade al final), con el guardado atómico de siempre. Si
el archivo tiene la clave de otra forma (`tema = { nombre = ... }`,
`tema.nombre = ...`) o no se puede leer, no se toca y se avisa: el tema
sigue puesto en la sesión.

### Qué manda sobre qué

De menos a más: el tema, `[colores]` (un rol suelto, por su clave), la
paleta del editor (`[editor] paleta` y `[colores.sintaxis]`) y, por encima de
todo, `NO_COLOR` y el modo ASCII. Un color de `[colores]` también mueve los
roles que se derivan de él y que el tema no fija (cambiar `acento` cambia la
regla del compás en darkvoid).

```toml
[tema]
nombre = "darkvoid"

[colores]
acento = "#ff8800"     # el acento de darkvoid, en naranja
borde = "#6a6a6a"      # bordes algo más claros que el gris oficial
```

### El editor

Con `[editor] paleta = "tema"` (lo de por defecto) el editor usa la paleta
del tema: la de darkvoid en darkvoid, la de Latte en Latte, la de siempre
(`oscura`) en sampler. Una paleta con nombre (`[editor] paleta =
"catppuccin-frappe"`) se respeta sobre cualquier tema, como antes; Ver ›
Editor › «Paleta del editor: la siguiente» pasa por todas, la del tema
incluida. `[editor] fondo` sin escribir sigue a `[tema] fondo`.

### Fondo

Con `fondo = "tema"` se pinta el fondo del tema en toda la pantalla (y en
cada ventana aparte), y los paneles flotantes y los menús, el suyo. Al salir
se vuelve a la pantalla de la terminal. Con `fondo = "terminal"` no se pinta
ningún fondo: sirve para terminales con transparencia o imagen de fondo.
Con un tema claro (`catppuccin-latte`) y `"terminal"` se avisa: sus colores
no se leen sobre una terminal oscura. `NO_COLOR` tampoco pinta fondos.

### Realce (`realce = true`)

darkvoid tiene en Neovim un «glow»: algunos grupos (palabras clave,
funciones, operadores...) brillan con el verde del acento. Una terminal no
puede dibujar un halo, así que `realce` es solo una **aproximación**: las
clases de código que en darkvoid brillan (palabras clave, funciones, la API,
definiciones, variables y operadores) se aclaran un 25 % hacia el blanco y
van en negrita. No hay sombra ni difuminado, y en 16 colores solo queda la
negrita. Apagado por defecto; vale con cualquier tema.

### Colores de la terminal

Cada tema se resuelve una vez según los colores de la terminal (truecolor si
`COLORTERM` lo dice, 16 con un `TERM` de consola como `linux`, si no 256;
para el editor, `[editor] sintaxis_colores` lo puede fijar). En 256 colores cada color va al más
cercano de la paleta xterm; en 16, cada tema tiene sus equivalentes de los
roles importantes (fondo, texto, acentos, estado, selección) para que sigan
distinguiéndose. `NO_COLOR` quita todo color y el modo ASCII cambia los
símbolos, con cualquier tema.

## Los roles

Un tema da una paleta base (fondo, texto, borde, dos acentos, correcto,
aviso, error, información, selección, cursor y ocho colores de pista) y, si
quiere, fija roles sueltos; los demás se derivan (el mismo que otro, o una
mezcla de dos). Todos se pueden cambiar en `[colores]` con su clave; la
tabla completa, con lo que pinta cada uno, en «Configuración: teclas y
colores» de la [guía](GUIA.md).

| Grupo | Claves |
| --- | --- |
| Superficies | `fondo`, `fondo_panel`, `fondo_popup`, `texto`, `tenue`, `borde`, `borde_foco`, `cabecera`, `texto_cabecera`, `seleccion`, `cursor`, `linea_actual`, `numeros_linea` |
| Acentos y estado | `acento`, `acento2`, `texto_sobre_acento`, `correcto`, `aviso`, `error`, `informacion`, `linea_error`, `aviso_pasos`, `busqueda` |
| Sample y transporte | `onda`, `cortes`, `corte_sonando`, `corte_hueco`, `corte_solape`, `sonando`, `texto_sonando`, `regla`, `regla_vacia`, `seccion`, `cue`, `mute`, `solo`, `grabando` |
| Medidores | `nivel`, `nivel_alto` (el último cuarto), `nivel_limitando`, `nivel_satura` |
| Ocupación y piano roll | `hueco`, `sugerencia`, `roll_tonica`, `roll_escala`, `roll_fuera`, `roll_variacion`, `roll_generado`, `roll_seleccion` |
| Visualizaciones | `espectro_bajo`, `espectro_medio`, `espectro_alto`, `scope`, `ruedas` |
| Pistas | los ocho de `[resaltado] colores` (el resaltado en vivo, el tracker y el piano roll) |
| Código | las clases de `[colores.sintaxis]`; si el tema no trae paleta del editor, se derivan de sus roles |

## Las ventanas aparte

Cada ventana aparte (editor, piano roll, espectro, dispositivos) lee
`config.toml` al arrancar y usa el mismo tema. Cuando cambia en la principal
(el selector, también al previsualizar), la principal le manda el **nombre**
del tema y la ventana lo resuelve con sus tablas y sus propios `[colores]`.
Solo se manda a las ventanas que al saludar dicen que lo entienden (un campo
más del saludo, `tema`): una ventana o una principal de una versión anterior
se siguen entendiendo, sin cambiar la versión del protocolo. Si la ventana no
conoce ese tema, se queda con el suyo y lo dice en su línea de estado.

## Contraste

Un test mide cada pareja de texto y fondo de cada tema en truecolor: 4,5:1
para el texto, los acentos y el texto sobre las insignias (`MUTE`, `SOLO`,
`LIMITADOR`...), y 3:1 para lo tenue, los bordes, los números de línea, los
medidores y las marcas de la onda. No se cambia ningún hex oficial: lo que
no llega queda en una tabla del test con un suelo justo por debajo de lo
medido. Las parejas que no llegan:

| Tema | Pareja | Medido | Mínimo |
| --- | --- | --- | --- |
| darkvoid | borde sobre el fondo (`#585858`, el gris oficial de comentarios y bordes) | 2,40:1 | 3 |
| darkvoid | números de línea sobre el fondo (el mismo gris; el `line_nr` oficial, `#404040`, se queda en 1,64:1) | 2,40:1 | 3 |
| sampler | negro sobre el rojo de la terminal (`MUTE`, `SATURA`; con la paleta xterm) | 3,60:1 | 4,5 |
| catppuccin-latte | texto sobre la selección (`surface1`) | 4,39:1 | 4,5 |
| catppuccin-latte | acento (`blue`) y su texto encima | 4,34:1 | 4,5 |
| catppuccin-latte | correcto y nivel (`green`) | 2,96:1 | 4,5 / 3 |
| catppuccin-latte | aviso, nivel limitando y las insignias amarillas (`yellow`) | 2,31:1 | 4,5 / 3 |
| catppuccin-latte | información (`teal`) | 3,31:1 | 4,5 |
| catppuccin-latte | nivel alto (`peach`) | 2,64:1 | 3 |

Lo demás llega: en darkvoid el texto da 9,37:1, el acento 12,64:1, el error
8,17:1 y lo tenue 3,34:1; en Frappé todo (el texto sobre la selección,
4,68:1). Las cifras de cada pareja: `cargo test -p tui medir_contraste --
--ignored --nocapture`. Las clases de código tienen su propia comprobación
(la de las paletas del editor) y otra de que las que se ven igual en un tema
son solo parejas revisadas que no salen juntas (en darkvoid, por ejemplo, un
número de Lua y una nota de la notación).

## Cómo añadir un tema

1. En `tui/src/theme/themes.rs`, una constante `Spec` con su nombre, una
   descripción de una línea, si es claro, la paleta base (`Base`: todos sus
   campos son obligatorios, el compilador lo exige), los roles que quiera
   fijar (`roles`), sus equivalentes de 16 colores (`ansi`) y, si tiene, su
   paleta del editor (`syntax`; sin ella se deriva de los roles).
2. Una línea en `THEMES` con esa constante.

Nada más: el selector, `[tema] nombre`, las ventanas aparte, los avisos y la
guía la leen de esa lista. Los tests recorren todos los temas (que todos los
roles tengan color, el contraste, las celdas clave de la pantalla, la
degradación a 256 y 16 colores): si el tema nuevo no llega a algún mínimo,
hay que cambiar el rol o anotar la pareja en `CONTRAST_EXCEPTIONS`
(`tui/src/tests/themes.rs`) con su motivo. Un test registra un tema de
prueba sin tocar la lista (`register_for_test`) y comprueba que funciona
entero. Si los colores vienen de otro proyecto, su licencia y su origen van
en «Créditos», aquí y en `CREDITOS.md`.

## Créditos

- **darkvoid** (el tema por defecto): <https://github.com/darkvoid-theme/darkvoid.nvim>,
  MIT, Copyright (c) 2024 aliqyanabid. Valores del commit
  `45be993a5617e05811b6b293c05e6aded7003cc9`. Solo los valores de color y la
  idea de cómo se reparten; ni código, ni textos, ni capturas.
- **Catppuccin** (Latte y Frappé): <https://github.com/catppuccin/catppuccin>,
  MIT, © Catppuccin.

Ver también [CREDITOS.md](../CREDITOS.md).

## Verificación de darkvoid

Los 33 colores de `lua/darkvoid/colors.lua` en el commit
`45be993a5617e05811b6b293c05e6aded7003cc9`, copiados a mano del repositorio.
Un test (`darkvoid_hex_match_the_analysed_repository`) comprueba que las
constantes de `tui/src/theme/darkvoid.rs` dicen lo mismo que esta tabla.

| Nombre en darkvoid | Hex |
| --- | --- |
| `fg` | `#c0c0c0` |
| `bg` | `#1c1c1c` |
| `cursor` | `#bdfe58` |
| `line_nr` | `#404040` |
| `visual` | `#303030` |
| `comment` | `#585858` |
| `string` | `#d1d1d1` |
| `func` | `#e1e1e1` |
| `kw` | `#f1f1f1` |
| `identifier` | `#b1b1b1` |
| `type` | `#a1a1a1` |
| `type_builtin` | `#c5c5c5` |
| `search_highlight` | `#1bfd9c` |
| `operator` | `#1bfd9c` |
| `bracket` | `#e6e6e6` |
| `preprocessor` | `#6a7a8a` |
| `bool` | `#66b2b2` |
| `constant` | `#b2d8d8` |
| `glow_color` | `#1bfd9c` |
| `added` | `#baffc9` |
| `changed` | `#ffffba` |
| `removed` | `#ffb3ba` |
| `pmenu_bg` | `#1c1c1c` |
| `pmenu_sel_bg` | `#1bfd9c` |
| `pmenu_fg` | `#c0c0c0` |
| `eob` | `#3c3c3c` |
| `border` | `#585858` |
| `title` | `#bdfe58` |
| `bufferline_selection` | `#1bfd9c` |
| `error` | `#dea6a0` |
| `warning` | `#d6efd8` |
| `hint` | `#bedc74` |
| `info` | `#7fa1c3` |
