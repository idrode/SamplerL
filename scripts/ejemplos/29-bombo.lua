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
