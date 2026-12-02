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
