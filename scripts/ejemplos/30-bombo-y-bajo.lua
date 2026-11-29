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
