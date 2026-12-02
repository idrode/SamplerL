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
