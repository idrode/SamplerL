-- 33-arp-corte.lua
bpm(170)
local amen = sample("amen.wav"):slice(8)
track("drums", amen):steps("1 . . .  . . 1 .  . . . .  . . . ."):gain(0.5)

-- Un corte tocado como arpegio: en una pista de cortes, C4 es el corte 1
-- tal cual. Aquí, la caja del break; con un sample de voz, una sílaba.
-- En los cortes no hay !: el acento es de volumen (acento_vol).
track("voz", amen:slice_at(3))
  :melody(arp("c4 eb4 g4 bb4", {
    modo = "diverge", div = "1/16", acento = "x . . .", acento_vol = 0.5,
  }))
  :gain(0.45)
