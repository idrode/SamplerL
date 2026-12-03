# Temas

Un tema cambia los colores de todo el programa: la ventana principal, el
editor (también flotante y en su ventana), el piano roll, el espectro, los
dispositivos y las visualizaciones. El análisis de darkvoid y el inventario de
colores están en [TEMAS-ESTADO.md](TEMAS-ESTADO.md).

## Créditos

- **darkvoid** (el tema por defecto): <https://github.com/darkvoid-theme/darkvoid.nvim>,
  MIT, Copyright (c) 2024 aliqyanabid. Valores del commit
  `45be993a5617e05811b6b293c05e6aded7003cc9`.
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
