# Temas globales: análisis e inventario

Lo que se miró antes de diseñar los temas globales (darkvoid por defecto y el
selector de temas): qué trae darkvoid, cómo se reparte en los roles de
SamplerL, qué colores estaban escritos a mano y qué se decidió. Es una
continuación del rediseño de la interfaz, no una fase nueva. El uso y la receta
para añadir un tema están en [TEMAS.md](TEMAS.md); el detalle de lo hecho, en
«Temas globales» de [ESTADO.md](ESTADO.md).

## 1. darkvoid.nvim

- Repositorio: <https://github.com/darkvoid-theme/darkvoid.nvim>, clonado con
  `git clone --depth 1` fuera de este repositorio, solo para leerlo.
- **Commit analizado: `45be993a5617e05811b6b293c05e6aded7003cc9`** (22 de
  noviembre de 2024).
- Licencia: MIT, «Copyright (c) [2024] [aliqyanabid]» (así, con los corchetes,
  en su `LICENSE`). Se copian solo los valores de color y la idea de
  asignación; ni código, ni textos, ni capturas.
- Archivos leídos: `lua/darkvoid/colors.lua` (la paleta y los grupos de
  resaltado de base, con el `glow`), `lua/darkvoid/config.lua` (carga de los
  plugins), `lua/darkvoid/init.lua`, `colors/darkvoid.lua`,
  `lua/darkvoid/plugins/*.lua` (gitsigns, treesitter, nvim-tree, telescope,
  lualine, bufferline, oil, nvim-cmp, which-key, nvim-notify),
  `lua/lualine/themes/darkvoid.lua`, `config.md` y `LICENSE`.

### 1.1 Paleta base

La fuente de verdad es `colors.lua` (`config.md` copia la tabla, con una
diferencia: allí `preprocessor` es `#4b8902`; en el código, `#6a7a8a`, que es
lo que se usa). Contraste medido (WCAG 2) sobre el fondo `#1c1c1c`:

| Nombre en darkvoid | Hex | Contraste | Qué es |
| --- | --- | --- | --- |
| `bg` | `#1c1c1c` | — | fondo |
| `fg` | `#c0c0c0` | 9,37 | texto |
| `kw` | `#f1f1f1` | 15,09 | palabras clave |
| `func` | `#e1e1e1` | 13,03 | funciones |
| `bracket` | `#e6e6e6` | 13,65 | delimitadores |
| `string` | `#d1d1d1` | 11,16 | cadenas |
| `type_builtin` | `#c5c5c5` | 9,87 | tipos de la librería |
| `identifier` | `#b1b1b1` | 7,95 | identificadores |
| `type` | `#a1a1a1` | 6,60 | tipos |
| `comment` | `#585858` | **2,40** | comentarios (en cursiva) |
| `border` | `#585858` | **2,40** | bordes (telescope) |
| `line_nr` | `#404040` | **1,64** | números de línea |
| `eob` | `#3c3c3c` | 1,54 | `~` tras el final del búfer |
| `visual` | `#303030` | 1,29 | fondo de la selección |
| `operator` | `#1bfd9c` | 12,64 | operadores; también `search_highlight`, `pmenu_sel_bg`, `bufferline_selection` y `glow_color` |
| `cursor` | `#bdfe58` | 14,19 | cursor; también `title` |
| `bool` | `#66b2b2` | 6,96 | booleanos |
| `constant` | `#b2d8d8` | 11,12 | constantes y números |
| `preprocessor` | `#6a7a8a` | 3,87 | preprocesador, anotaciones |
| `added` | `#baffc9` | 14,80 | git: añadido |
| `changed` | `#ffffba` | 16,45 | git: cambiado |
| `removed` | `#ffb3ba` | 10,07 | git: quitado |
| `error` | `#dea6a0` | 8,17 | diagnóstico: error |
| `warning` | `#d6efd8` | 13,96 | diagnóstico: aviso |
| `hint` | `#bedc74` | 11,10 | diagnóstico: pista |
| `info` | `#7fa1c3` | 6,32 | diagnóstico: información |
| `pmenu_bg`, `pmenu_fg` | `#1c1c1c`, `#c0c0c0` | — | menús emergentes (los de `bg` y `fg`) |

Es casi monocromo: once grises y cinco acentos (el verde `#1bfd9c`, la lima
`#bdfe58`, los dos cian apagados `#66b2b2` y `#b2d8d8` y el azul `#7fa1c3`),
más los tonos pastel de git y de los diagnósticos.

### 1.2 Cómo asigna los grupos

- **Código** (`Comment`, `String`, `Function`, `Keyword`, `Identifier`,
  `Type`, `PreProc`, `Boolean`, `Constant`, `Operator`, `Delimiter` y los
  `@…` de treesitter): cada grupo, su gris; solo el operador (verde), los
  booleanos y las constantes (cian) y los números (`@number` = `constant`)
  llevan color. El comentario, en cursiva. `@string.escape` y
  `@punctuation.special` van en el verde del operador.
- **Editor**: `Normal` (`fg` sobre `bg`), `Cursor` (lima), `LineNr`
  (`#404040`), `Visual` (fondo `#303030`), `Search`/`IncSearch` (verde y en
  negrita, sin fondo), `EndOfBuffer` (`#3c3c3c`). No define `CursorLine`.
- **Diagnósticos**: error, aviso, pista e información en sus cuatro colores;
  el subrayado, con su color (`sp`).
- **Menús** (`Pmenu`, `PmenuSel`): el menú, en el fondo y el texto normales;
  lo elegido, con el fondo verde y el texto del color del fondo, en negrita.
- **Plugins** (el análogo en SamplerL, entre paréntesis):
  - nvim-tree y oil (el explorador): carpetas en `func`, la abierta en `kw`,
    la raíz en `type`, la vacía en `comment`, los archivos especiales en el
    verde y en negrita, la línea del cursor en lima y en negrita.
  - lualine (la cabecera y la barra de ayuda): la sección central con el
    fondo `line_nr` (`#404040`) y el texto `bracket`; la del modo, con el
    fondo `bool` y el texto del fondo; con `glow`, negrita.
  - telescope (la paleta de comandos y los selectores): borde `border`,
    título en lima y en negrita, lo elegido con el fondo `visual` y en
    negrita, el `>` y las coincidencias en verde.
  - bufferline (las pestañas del dock): la elegida en verde y en negrita,
    las demás en `fg`, los separadores en `line_nr`.
  - nvim-cmp (el autocompletado): lo que coincide en lima y en negrita, lo
    obsoleto en `comment` y en cursiva, los tipos en `kw`.
  - nvim-notify (los mensajes): el borde, el icono y el título en el color
    del nivel (error, aviso, información). Usa `colors.warn`, que no existe
    en la paleta (es `warning`): en el original el aviso se queda sin color.
  - which-key (la referencia de teclas): las teclas y las descripciones en
    `func`, los grupos en `kw` y en negrita, los separadores en `comment`.
  - gitsigns: `added`, `changed`, `removed`. Sin equivalente directo en
    SamplerL; se usan como estado (correcto, aviso de la interfaz, aviso de
    los pasos).
- **Glow** (`glow = true`): a `Function`, `Keyword`, `Identifier`,
  `Operator` y sus `@…` les añade `gui=bold guisp=#1bfd9c`. Neovim solo usa
  `guisp` para el color del subrayado y del ondulado, así que lo que se ve es
  la negrita; lualine pone en negrita algunas secciones. No hay resplandor de
  verdad: depende de cómo dibuje la negrita la terminal (algunas la aclaran).
- **Transparencia** (`transparent = true`): `Normal`, `Cursor`, `Pmenu`,
  which-key y las secciones de lualine pasan a `bg = NONE` (el fondo de la
  terminal).

## 2. De darkvoid a los roles de SamplerL

| Grupo de darkvoid | Rol de SamplerL | Hex |
| --- | --- | --- |
| `Normal` bg | `fondo`, `fondo_panel` | `#1c1c1c` |
| `Pmenu` bg | `fondo_popup` (menús, paleta, autocompletado, ventanas flotantes) | `#1c1c1c` |
| `Normal` fg, `Pmenu` fg | `texto` | `#c0c0c0` |
| derivado: mezcla de `fg` y `bg` al 50 % | `tenue` (texto secundario) | `#6e6e6e` (3,34:1) |
| `TelescopeBorder` | `borde` | `#585858` |
| bufferline elegido, `PmenuSel` bg | `acento`, `borde_foco`, `regla` | `#1bfd9c` |
| `PmenuSel` fg | `texto_sobre_acento` | `#1c1c1c` |
| `Cursor`, `TelescopePromptTitle` | `cursor`, `acento2`, `cortes` (marcas de la onda) | `#bdfe58` |
| `Visual` | `seleccion` | `#303030` |
| lualine sección c (fondo), `LineNr` | `cabecera` | `#404040` |
| lualine sección c (texto) | `texto_cabecera` | `#e6e6e6` |
| `DiagnosticError` | `error`, `silencio_pista` (mute), `grabando` | `#dea6a0` |
| GitSigns `changed` | `aviso` (limitador, confirmaciones, solapes), `solo` | `#ffffba` |
| GitSigns `removed` | `aviso_pasos` | `#ffb3ba` |
| GitSigns `added` | `correcto`, `nivel` (medidor bajo) | `#baffc9` |
| `DiagnosticInfo` | `informacion` | `#7fa1c3` |
| `DiagnosticHint` | pista del linter | `#bedc74` |
| `DiagnosticWarn` | aviso del linter en el editor | `#d6efd8` |
| `Comment` | `comentario`, `silencio` (notación), números de línea | `#585858` |
| `Keyword` | `palabra_clave` (negrita) | `#f1f1f1` |
| `Function` | `funcion`, `funcion_api` (negrita), `definicion` (subrayado no: cursiva) | `#e1e1e1` |
| `Delimiter`, `@punctuation.*` | `separador`, `delimitador` | `#e6e6e6` |
| `String` | `cadena` | `#d1d1d1` |
| `@type.builtin` | `parametro` | `#c5c5c5` |
| `Identifier`, `@field`, `@variable` | `clave`, `variable` (`fg`) | `#b1b1b1`, `#c0c0c0` |
| `Type` | `biblioteca` | `#a1a1a1` |
| `Operator` | `operador`, `acento` y `legato` (notación), `modificador` | `#1bfd9c` |
| `Boolean` | `constante` (`true`, `false`, `nil`), `corte` (notación) | `#66b2b2` |
| `Constant`, `@number` | `numero`, `nota` | `#b2d8d8` |
| `PreProc`, `@annotation` | `efecto_paso` | `#6a7a8a` |
| `DiagnosticError` + subrayado | `invalido` | `#dea6a0` |
| `EndOfBuffer` | `roll_escala` (filas de la escala del piano roll) | `#3c3c3c` |

Sin equivalente en darkvoid, decididos aquí (derivados, nunca un hex oficial
cambiado):

- **Medidores**: bajo `#baffc9` (`added`), medio `#ffffba` (`changed`), alto
  `#bdfe58` (lima), saturación `#dea6a0` (error).
- **Onda**: la onda en `fg`, las marcas de los cortes en lima, el corte que
  suena en el verde, los huecos en `tenue` y los solapes en el aviso.
- **Paso que suena** en el tracker: el verde mezclado con el fondo al 35 %
  (`#145d3f`) con el texto `kw` (`#f1f1f1`, 6,97:1).
- **Línea actual** del editor: mezcla de `bg` y `visual` (`#262626`): darkvoid
  no define `CursorLine`.
- **Pistas** (resaltado en vivo, colores de pista): ocho de la paleta, de
  luminosidad y tono distintos: verde, lima, `bool`, azul de `info`, error,
  `changed`, `constant` y `kw`.
- **Visualizaciones**: el espectro de `tenue` a `fg` a verde; el scope y las
  ruedas en el verde.
- **Fondos del tracker y del piano roll** (huecos, sugerencias, tónica,
  escala, selección): mezclas del fondo con el error, con el correcto, con el
  verde o con `visual`, para que el texto encima siga leyéndose.

## 3. Monocromía: cómo se separan las clases

darkvoid distingue el código casi solo por la luz. Con su paleta, las clases
quedan así:

- Por color: operador, acento y legato y modificador (verde), constante y
  corte (cian `#66b2b2`), número y nota (cian claro), efecto del paso (azul
  gris), inválido (rojo pálido, subrayado), comentario y silencio (gris
  oscuro).
- Por luz y atributo, entre los grises: palabra clave `#f1f1f1` en negrita;
  función de la API `#e1e1e1` en negrita; función `#e1e1e1`; definición
  `#e1e1e1` en cursiva; delimitador y separador `#e6e6e6`; cadena `#d1d1d1`;
  parámetro `#c5c5c5`; variable `#c0c0c0`; clave `#b1b1b1`; biblioteca
  `#a1a1a1`; comentario `#585858` en cursiva.

**Pares ambiguos** (distintos para el test, que pide color o atributo, pero
difíciles de ver):

- `variable` (`#c0c0c0`) y `clave` (`#b1b1b1`): 1,2:1 entre ellos; en
  darkvoid los dos son `Identifier`.
- `separador` y `delimitador`: el mismo `#e6e6e6` (como en darkvoid,
  `Delimiter`); se acepta: los dos son puntuación.
- `funcion` y `delimitador` (`#e1e1e1` y `#e6e6e6`): se distinguen por la
  forma, no por el color.
- `operador`, `acento`, `legato` y `modificador`: el mismo verde; `acento` en
  negrita. Dentro de la notación se leen por el carácter (`!`, `/`, `_`).
- `comentario` y `silencio`: el mismo gris; el comentario en cursiva.

Con 16 colores todo esto se junta en blanco, gris y gris oscuro: se mantienen
aparte las clases importantes (palabra clave, comentario, cadena, número,
función de la API y nota) con verde, cian, negrita y cursiva (test).

## 4. Inventario de SamplerL (antes de empezar)

### 4.1 Lo que había

- `tui/src/theme.rs`: `Theme` (un `struct` `Copy` con 23 colores con nombre,
  los 8 del resaltado y sus apagados, el estilo del resaltado y el
  `SyntaxTheme`), `NAMES` y `DESCRIPTIONS` de `[colores]`, `Theme::set`, el
  tema del hilo que dibuja (`thread_local`), `parse`, `downgrade` (a 256),
  `downgrade16`, `dimmed`, `rgb`, `luminance` y `contrast`.
- `tui/src/syntax.rs` y `tui/src/syntax/catppuccin.rs`: las paletas del
  editor (`oscura`, `clara`, `contraste`, `catppuccin-latte`,
  `catppuccin-frappe`) con sus `EditorColors`, `SyntaxConfig`
  (`[editor] paleta`, `sintaxis*`, `fondo`, `[colores.sintaxis]`), `Depth`
  (truecolor, 256, 16) y `SyntaxTheme::build`.
- `tui/src/config.rs`: `[colores]` se aplicaba al `Theme` al leerlo, ya
  degradado; `[colores.sintaxis]` y `[editor] paleta` van a `SyntaxConfig`;
  `[resaltado] colores` y `estilo`, al `Theme`; `NO_COLOR` solo apagaba la
  sintaxis.
- Ventanas aparte (editor, piano roll, espectro, dispositivos): cada proceso
  lee su `config.toml` y pone su `Theme` al arrancar (`main.rs`).
- Caché del dibujo en reposo: `App::idle_key` (huella del estado) en
  `run_terminal`; con la misma huella el cuadro se salta.
- En sesión: «Paleta del editor: la siguiente» rehace el `SyntaxTheme`.

### 4.2 Colores escritos a mano fuera de `theme.rs`

(Sin contar los tests ni las paletas de `syntax.rs` y `catppuccin.rs`, que son
parte del módulo de temas.)

| Archivo | Líneas (antes) | Qué |
| --- | --- | --- |
| `tui/src/ui.rs` | 157 | choque «medio» en `Yellow` |
| `tui/src/ui.rs` | 622, 695, 778, 1422, 1586 | texto `Black` sobre el acento (listas, línea de tiempo) |
| `tui/src/ui.rs` | 705 | confirmación en `Yellow` |
| `tui/src/ui.rs` | 718 | texto informativo en `Cyan` |
| `tui/src/ui.rs` | 809-826 | `Black` sobre `Yellow` (marcas de bloques y ranuras) |
| `tui/src/ui.rs` | 970 | búsqueda: `Black` sobre el aviso |
| `tui/src/ui.rs` | 972 | selección del editor en `LightBlue` |
| `tui/src/ui.rs` | 1002 | `Reset` (comparación, no pinta) |
| `tui/src/ui.rs` | 1119, 1202 | `Black` sobre colores de estado |
| `tui/src/ui.rs` | 1340 | resaltado en vivo: `Black` sobre la pista |
| `tui/src/ui.rs` | 1454, 3207 | medidor limitando en `Yellow` |
| `tui/src/ui.rs` | 1465, 3219 | `LIMITADOR`/`LIM`: `Black` sobre `Yellow` |
| `tui/src/ui.rs` | 1469, 3227, 3455 | `SATURA`/`SAT`/`MUTE`: `Black` sobre el error |
| `tui/src/ui.rs` | 1495 | metrónomo en `Yellow` |
| `tui/src/ui.rs` | 1505, 1511 | variante y pánico: `Black` sobre color |
| `tui/src/ui.rs` | 2172, 2180, 2185 | número del corte: `Black` sobre las marcas o el acento |
| `tui/src/ui.rs` | 2643 | paso que suena: `White` sobre `Blue` |
| `tui/src/ui.rs` | 2977, 2979 | ocupación: `Black` sobre hueco y sugerencia |
| `tui/src/ui.rs` | 3173, 3179 | mezclador: `M`/`S` en `Black` y el solo en `Yellow` |
| `tui/src/ui.rs` | 3457 | `SOLO`: `Black` sobre `Yellow` |
| `tui/src/menu.rs` | 324, 413, 432 | menús: `Black` sobre el acento |
| `tui/src/files_panel.rs` | 179, 234 | explorador: `Black` sobre el acento |
| `tui/src/screen.rs` | 470 | `Black` sobre el acento |
| `tui/src/viz/*`, `bar_line.rs` | — | sin literales: usaban `accent()`, `dim()` y `wave_color()` |

Además, los paneles dibujaban sin fondo ni texto (los de la terminal), y los
`Clear` de los paneles y los menús dejaban el fondo de la terminal.

## 5. Decisiones

- **Un solo sistema**: el `Theme` de siempre crece con los roles nuevos; las
  paletas del editor siguen siendo `syntax::Palette` y cada tema lleva la
  suya (o una derivada de sus roles). Nada de un sistema nuevo junto al viejo.
- **Registro de roles**: una macro (`roles!` en `tui/src/theme/roles.rs`)
  declara cada rol una vez: su campo en `Theme`, su clave en `[colores]`, su
  regla de derivación y su descripción para la guía. El enum `Role`, la lista
  de claves, la estructura `Colors` y la tabla de la guía salen de ahí.
- **Primarios y derivados**: un tema da la paleta base (`Base`: superficies,
  acentos, estado y los ocho colores de pista; todos obligatorios, lo
  garantiza el tipo) y, si quiere, sobrescrituras de roles. Los demás roles
  se derivan (el mismo que otro, o la mezcla de dos). Una sobrescritura del
  usuario en `[colores]` se propaga a los derivados que no se fijaron (si
  cambia el acento, cambia la regla del compás).
- **`sampler`**: todos sus roles fijados a mano con los colores de antes, así
  que nada se deriva y se ve idéntico (los tests de pantalla no cambian).
- **Fondo**: con `[tema] fondo = "tema"` se pinta el fondo y el texto del tema
  en toda la pantalla al empezar cada cuadro; los `Clear` de los paneles y
  los menús repintan su fondo. Con `"terminal"`, nada (como antes). Al salir
  se restaura la pantalla de la terminal (pantalla alternativa).
- **Monocromía**: ver la sección 3.
- **Contraste**: no se cambia ningún hex oficial. En darkvoid no llegan a
  3:1 el comentario y el borde (`#585858`, 2,40:1); los números de línea usan
  ese mismo gris oficial en vez de `#404040` (1,64:1), porque las excepciones
  nunca bajan de 2:1 (regla de las paletas). Quedan fijados en un test.
- **Persistencia**: se reescribe solo la línea `nombre` de `[tema]` en
  `config.toml` (o se añade la sección), como ya se hace con
  `[dispositivos]`, con `script::atomic`; el resultado se vuelve a leer con
  `toml` y, si no dice lo esperado o la clave está en otra forma (en línea,
  con puntos), no se toca el archivo y se avisa.
- **Ventanas aparte**: el saludo de una ventana nueva lleva un campo más,
  `tema`, que un binario de antes ignora; la principal solo manda `tema` (el
  nombre) a las ventanas que lo anunciaron. La ventana lo resuelve con sus
  tablas y sus `[colores]`; si no lo conoce, se queda con el suyo y lo avisa.
