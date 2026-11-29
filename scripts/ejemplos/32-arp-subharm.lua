-- 32-arp-subharm.lua
bpm(110)
local sh = subharm{
  o1 = { div = 1, rdiv = 4, pan = -0.4 },
  s1 = { div = 2, rdiv = 3, pan = 0.4, level = 0.6 },
  cutoff = 1400, res = 0.4,
}
-- Un acorde de cuatro notas, de los extremos al centro, en corcheas que
-- suenan la mitad de su tiempo; la cuarta de cada cuatro, en silencio.
track("sh", sh)
  :melody(arp("c3 eb3 g3 bb3", {
    modo = "converge", div = "1/8", gate = 0.5, silencios = "x x x .",
  }))
