-- 34-fm-piano.lua
bpm(92)
-- Un piano eléctrico con dos operadores: la portadora (el 1) suena y el
-- modulador (el 2, en 1:1) le da el brillo. La envolvente del modulador
-- cae deprisa (d = 600, s = 0.1): cada nota empieza con un golpe brillante
-- que se suaviza. Con vel2 = 0.9, tocar fuerte brilla más.
local piano = fm{
  ops = {
    { ratio = 1, nivel = 1, a = 1, d = 1800, s = 0.25, r = 400, vel = 0.8, tecla = 0.2 },
    { ratio = 1, nivel = 0.35, a = 1, d = 600, s = 0.1, r = 400, vel = 0.9, tecla = 0.5 },
  },
  fb = 0.1,
}
track("piano", piano)
  :melody("c3+eb3+g3 _ _ _  . . bb2+d3+f3@0.6 _  _ _ . .  ab2+c3+eb3 _ _ _")
  :gain(0.45)
