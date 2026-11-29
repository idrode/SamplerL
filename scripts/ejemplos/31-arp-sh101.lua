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
