-- 36-fm-bajo.lua
bpm(124)
local amen = sample("amen.wav"):slice(8)
track("drums", amen)
  :steps("1 . . .  3 . . .  1 . 1 .  3 . . .")
  :gain(0.5)

-- Un bajo FM metálico: mono con legato (las notas con / se deslizan), el
-- modulador en 1:1 con realimentación y un índice que cae en cada nota.
-- El índice sube a lo largo de dos compases: de redondo a metálico.
track("bajo", fm{ preset = "bajo", nivel2 = ramp(0.2, 0.7, "2 compases") })
  :melody("c . c c/  eb . c . g1 . bb1 c/  . c eb f")
  :gain(0.6)
