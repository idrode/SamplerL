-- 35-fm-campana.lua
bpm(100)
-- Una campana: el modulador en un ratio con decimales (3,5) da parciales
-- que no son armónicos de la nota, y se apaga más despacio que el golpe.
-- Debajo, el mismo sonido de partida con el modulador en 2 (entero):
-- suena armónico, más a órgano que a campana.
track("campana", fm{ preset = "campana" })
  :melody("c5 . . .  g4 . . .  eb5 . . .  . . . .")
  :gain(0.7)
track("armonica", fm{ preset = "campana", ratio2 = 2 })
  :melody(". . . .  . . . .  . . . .  c4 . . .")
  :gain(0.6)
