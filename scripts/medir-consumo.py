#!/usr/bin/env python3
"""Mide el consumo de la interfaz (`tui --edit`) sin terminal ni tarjeta.

Arranca `target/release/tui --edit` en un pseudoterminal de un tamaño fijo
(sin `--allow-audio`: el motor suena por la salida nula), contesta a las
preguntas de la terminal, y durante un tiempo fijo por escenario mide:

- la CPU de cada hilo (utime + stime de /proc/<pid>/task/*/stat), en % de
  un núcleo: `ui` es el hilo principal (entrada, lógica y dibujo), `audio`
  el de la salida nula (el callback del motor), y el resto, aparte;
- los bytes por segundo que la interfaz escribe a la terminal (lo que el
  emulador tendría que pintar) y los cuadros (cada sincronización o cada
  ráfaga de escritura separada por más de 2 ms).

No mide el emulador de terminal: para eso, mirar su proceso con `top`
mientras la interfaz corre de verdad.

Uso:
  scripts/medir-consumo.py [--segundos 10] [--tamanos 80x24,200x50]
                           [--escenarios parado,sonando,visual,raton]
                           [--bin target/release/tui[,otro/tui]] [--repeticiones 3]
                           [--midi] [--hilos] [--csv salida.csv]
                           [--config "[interfaz]\\nbajo_consumo = true"]
                           [--teclas '\\x1bm']

Escenarios:
  parado   la canción cargada y parada con Ctrl-Espacio, sin tocar nada
  sonando  la canción tal como se carga (suena sola): el break y el bajo (scripts/consumo/cancion.lua)
  visual   sonando, con scope y espectro por pista desde Lua
           (scripts/consumo/visual.lua)
  espectro sonando, con el espectro del master pedido (Alt-M; apagado por
           defecto, como el scope)
  larga    sonando, con el texto de una canción de 120 líneas y ocho pistas
           (scripts/consumo/larga.lua)
  raton    sonando, con el ratón moviéndose sin botón a 60 eventos por segundo
  raton-parado  parado, con el ratón moviéndose
  raton-ctrl  sonando, con el ratón moviéndose con Ctrl (resalta el número
           que hay debajo: mira el texto en cada movimiento)
  ajuste   sonando, ajustando un número sin parar: Alt-A 30 veces por
           segundo sobre el `:gain(0.7)` de la línea 10 (un gesto que no
           acaba: sube hasta 4 y sigue escribiéndose)
  ajuste-pesado  como ajuste, sobre el `:gain(0.8)` de la línea 19 de la
           receta más pesada de las deterministas
           (scripts/ejemplos/28-mod-por-golpe.lua): mide la evaluación en
           sombra (cada paso evalúa el script en otro hilo); la columna
           `proceso` es la CPU del proceso entero (también la de los hilos
           cortos de cada evaluación, que no salen por hilo)
  editando sonando, escribiendo en el editor: una letra y su borrado, unas
           7 teclas por segundo (el diagnóstico en vivo y el linter)
  ventana-espectro  sonando, con la ventana del espectro estéreo abierta
           (Ventanas › «Espectro», atada a Alt-S en la configuración de la
           medición) en otro pseudoterminal del mismo tamaño: la columna
           `ventana` es la CPU de ese proceso y `kB/s v.` lo que escribe; la
           de la principal incluye el cálculo y el envío de los cuadros

--teclas manda esas teclas al abrir, antes de medir y en todos los
escenarios, con los escapes de Python: '\\x1bm' es Alt-M (el scope y el
espectro del master), '\\x1b7' Alt-7 (el scope).
"""

import argparse
import os
import pty
import re
import select
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import tempfile
import termios
import fcntl
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TICK = os.sysconf("SC_CLK_TCK")


def slow_cpus():
    """Las CPU de menos frecuencia máxima (los núcleos de eficiencia de un
    M1/M2; vacío si todas son iguales)."""
    freqs = {}
    base = "/sys/devices/system/cpu"
    for name in os.listdir(base):
        if re.fullmatch(r"cpu\d+", name):
            try:
                with open(f"{base}/{name}/cpufreq/cpuinfo_max_freq") as f:
                    freqs[int(name[3:])] = int(f.read())
            except OSError:
                pass
    if not freqs or len(set(freqs.values())) == 1:
        return set()
    top = max(freqs.values())
    return {cpu for cpu, freq in freqs.items() if freq < top}


def thread_cpu(pid, tid):
    """La CPU donde corrió el hilo la última vez."""
    try:
        with open(f"/proc/{pid}/task/{tid}/stat") as f:
            stat = f.read()
    except OSError:
        return None
    return int(stat[stat.rindex(")") + 2 :].split()[36])


def process_ticks(pid):
    """utime + stime del proceso entero (con los hilos que ya acabaron)."""
    with open(f"/proc/{pid}/stat") as f:
        stat = f.read()
    fields = stat[stat.rindex(")") + 2 :].split()
    return int(fields[11]) + int(fields[12])


def thread_times(pid):
    """{tid: (nombre, ticks)} de los hilos del proceso."""
    out = {}
    base = f"/proc/{pid}/task"
    for tid in os.listdir(base):
        try:
            with open(f"{base}/{tid}/stat") as f:
                stat = f.read()
        except OSError:
            continue
        name = stat[stat.index("(") + 1 : stat.rindex(")")]
        fields = stat[stat.rindex(")") + 2 :].split()
        out[int(tid)] = (name, int(fields[11]) + int(fields[12]))
    return out


class Pty:
    """La interfaz en un pseudoterminal: cuenta lo que escribe y contesta
    a las preguntas que hace al arrancar."""

    def __init__(self, argv, cols, rows, env):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(ROOT)
            os.execvpe(argv[0], argv, env)
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        os.kill(self.pid, signal.SIGWINCH)
        self.lock = threading.Lock()
        self.bytes = 0
        self.writes = 0
        self.frames = 0
        self.last_write = 0.0
        self.alive = True
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()

    def read(self):
        while self.alive:
            try:
                r, _, _ = select.select([self.fd], [], [], 0.1)
                if not r:
                    continue
                data = os.read(self.fd, 1 << 16)
            except OSError:
                return
            if not data:
                return
            now = time.monotonic()
            with self.lock:
                self.bytes += len(data)
                self.writes += 1
                # Un cuadro: o la sincronización de ratatui, o una ráfaga
                # separada de la anterior.
                syncs = data.count(b"\x1b[?2026h")
                if syncs:
                    self.frames += syncs
                elif now - self.last_write > 0.002:
                    self.frames += 1
                self.last_write = now
            # Preguntas de la terminal: atributos (DA1) y posición del
            # cursor. El protocolo de teclado de kitty no se anuncia (como
            # en tmux): Ctrl-Espacio llega como NUL.
            if b"\x1b[c" in data:
                self.send(b"\x1b[?62;22c")
            if b"\x1b[6n" in data:
                self.send(b"\x1b[1;1R")

    def send(self, data):
        try:
            os.write(self.fd, data)
        except OSError:
            pass

    def counters(self):
        with self.lock:
            return self.bytes, self.writes, self.frames

    def close(self):
        self.send(b"\x11")  # Ctrl-Q, por si sale sola
        time.sleep(0.2)
        try:
            os.kill(self.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            os.waitpid(self.pid, 0)
        except ChildProcessError:
            pass
        self.alive = False


def mouse_mover(term, cols, rows, stop):
    """Movimientos sin botón (SGR 1006, como kitty), 60 por segundo, que
    recorren la pantalla."""
    i = 0
    while not stop.is_set():
        x = 1 + (i * 7) % cols
        y = 1 + (i * 3) % rows
        term.send(f"\x1b[<35;{x};{y}M".encode())
        i += 1
        time.sleep(1 / 60)


def ctrl_mouse_mover(term, cols, rows, stop):
    """Como `mouse_mover`, con Ctrl (35 + 16)."""
    i = 0
    while not stop.is_set():
        x = 1 + (i * 7) % cols
        y = 1 + (i * 3) % rows
        term.send(f"\x1b[<51;{x};{y}M".encode())
        i += 1
        time.sleep(1 / 60)


def adjuster(term, stop):
    """Alt-A 30 veces por segundo (el número del cursor sube)."""
    while not stop.is_set():
        term.send(b"\x1ba")
        time.sleep(1 / 30)


def typist(term, stop):
    """Escribe en el editor: una letra y la borra, ~7 teclas por segundo
    (como quien escribe despacio, con pausas que dejan correr el linter)."""
    i = 0
    while not stop.is_set():
        term.send(b"x" if i % 2 == 0 else b"\x7f")
        i += 1
        time.sleep(0.15)


def measure(args, binary, scenario, cols, rows, env):
    script = {
        "visual": "scripts/consumo/visual.lua",
        "larga": "scripts/consumo/larga.lua",
        "ajuste-pesado": "scripts/ejemplos/28-mod-por-golpe.lua",
    }.get(scenario, "scripts/consumo/cancion.lua")
    argv = [binary, "--edit", script] + (["--allow-midi"] if args.midi else [])
    term = Pty(argv, cols, rows, env)
    time.sleep(args.arranque)
    keys = args.teclas.encode().decode("unicode_escape").encode("latin-1")
    if scenario == "espectro":
        keys += b"\x1bm"  # Alt-M
    if scenario == "ventana-espectro":
        keys += b"\x1bs"  # Alt-S: ventana_espectro (ver main)
    if keys:
        term.send(keys)
        time.sleep(0.5)
    # La ventana del espectro, a mano (sin [editor] terminal, la principal
    # escucha y espera): otro proceso en su pseudoterminal.
    window = None
    if scenario == "ventana-espectro":
        window = Pty([binary, "--window-spectrum", script], cols, rows, env)
    # Al cargar, la canción ya suena: parado es Ctrl-Espacio (paro).
    if scenario in ("parado", "raton-parado"):
        term.send(b"\x00")
    time.sleep(1.0)
    stop = threading.Event()
    mover = None
    if scenario == "raton-ctrl":
        mover = threading.Thread(target=ctrl_mouse_mover, args=(term, cols, rows, stop), daemon=True)
        mover.start()
        time.sleep(0.5)
    elif scenario.startswith("raton"):
        mover = threading.Thread(target=mouse_mover, args=(term, cols, rows, stop), daemon=True)
        mover.start()
        time.sleep(0.5)
    if scenario in ("ajuste", "ajuste-pesado"):
        down = 9 if scenario == "ajuste" else 18
        term.send(b"\x1b[B" * down)  # a la línea del :gain
        time.sleep(0.3)
        mover = threading.Thread(target=adjuster, args=(term, stop), daemon=True)
        mover.start()
        time.sleep(0.5)
    if scenario == "editando":
        mover = threading.Thread(target=typist, args=(term, stop), daemon=True)
        mover.start()
        time.sleep(0.5)
    t0 = thread_times(term.pid)
    p0 = process_ticks(term.pid)
    b0, w0, f0 = term.counters()
    if window:
        wt0 = thread_times(window.pid)
        wb0 = window.counters()[0]
    start = time.monotonic()
    # Dónde corre cada hilo, mirado a menudo (en un M1/M2, un núcleo de
    # eficiencia a poca frecuencia da más % por el mismo trabajo).
    slow = slow_cpus()
    seen = {}
    while time.monotonic() - start < args.segundos:
        for tid in t0:
            cpu = thread_cpu(term.pid, tid)
            if cpu is not None:
                hits = seen.setdefault(tid, [0, 0])
                hits[0] += cpu in slow
                hits[1] += 1
        time.sleep(0.05)
    elapsed = time.monotonic() - start
    t1 = thread_times(term.pid)
    p1 = process_ticks(term.pid)
    b1, w1, f1 = term.counters()
    window_cpu = window_kbps = None
    if window:
        wt1 = thread_times(window.pid)
        wb1 = window.counters()[0]
        window_cpu = sum(
            100.0 * (ticks - wt0.get(tid, (name, ticks))[1]) / TICK / elapsed
            for tid, (name, ticks) in wt1.items()
        )
        window_kbps = (wb1 - wb0) / elapsed / 1024
        window.close()
    stop.set()
    term.close()

    pid = term.pid
    threads = {}
    for tid, (name, ticks) in t1.items():
        before = t0.get(tid, (name, ticks))[1]
        pct = 100.0 * (ticks - before) / TICK / elapsed
        if tid == pid:
            label = "ui"
        else:
            label = f"{name}:{tid - pid}"
        threads[label] = pct
    # El hilo del audio: el que más gasta de los otros sonando; parado, el
    # que gasta algo con regularidad. Se marca el de más CPU que no es ui.
    others = sorted(((v, k) for k, v in threads.items() if k != "ui"), reverse=True)
    audio = others[0][1] if others else None
    def slow_share(label):
        tid = term.pid if label == "ui" else next((t for t in t1 if f"{t1[t][0]}:{t - term.pid}" == label), None)
        hits = seen.get(tid)
        return 100.0 * hits[0] / hits[1] if hits and hits[1] and slow else None

    return {
        "lentos_ui": slow_share("ui"),
        "lentos_audio": slow_share(audio) if audio else None,
        "escenario": scenario,
        "tamano": f"{cols}x{rows}",
        "ui": threads.get("ui", 0.0),
        "audio": threads.get(audio, 0.0) if audio else 0.0,
        "otros": sum(v for k, v in threads.items() if k not in ("ui", audio)),
        "total": sum(threads.values()),
        "proceso": 100.0 * (p1 - p0) / TICK / elapsed,
        "kB/s": (b1 - b0) / elapsed / 1024,
        "cuadros/s": (f1 - f0) / elapsed,
        "escrituras/s": (w1 - w0) / elapsed,
        "hilos": threads,
        "ventana": window_cpu,
        "ventana kB/s": window_kbps,
    }


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--segundos", type=float, default=10.0)
    p.add_argument("--arranque", type=float, default=3.0)
    p.add_argument("--tamanos", default="80x24,200x50")
    p.add_argument("--escenarios", default="parado,sonando,visual,espectro,raton,raton-parado")
    p.add_argument(
        "--bin",
        default=os.path.join(ROOT, "target/release/tui"),
        help="binario, o varios separados por comas para compararlos (se alternan)",
    )
    p.add_argument(
        "--repeticiones",
        type=int,
        default=1,
        help="veces que se mide cada caso (alternando los binarios); sale la mediana",
    )
    p.add_argument("--csv")
    p.add_argument("--hilos", action="store_true", help="enseña cada hilo")
    p.add_argument("--midi", action="store_true", help="con --allow-midi (la espera del bucle baja a 2 ms)")
    p.add_argument("--bloques", type=int, default=0, help="siembra la biblioteca global con tantos bloques")
    p.add_argument(
        "--config",
        default="",
        help='el config.toml de la medición, p. ej. "[interfaz]\\nbajo_consumo = true"',
    )
    p.add_argument(
        "--teclas",
        default="",
        help="teclas que mandar al abrir, con escapes: '\\x1bm' es Alt-M (scope y espectro del master)",
    )
    args = p.parse_args()

    if not os.path.exists(os.path.join(ROOT, "renders/synth_break.wav")):
        os.makedirs(os.path.join(ROOT, "renders"), exist_ok=True)
        subprocess.run(
            ["cargo", "run", "-q", "--release", "-p", "engine", "--example", "synth_break", "--", "renders/synth_break.wav"],
            cwd=ROOT,
            check=True,
        )
    # Configuración, bloques e historial aparte: la medición no depende
    # de la configuración del usuario ni le escribe nada.
    home = tempfile.mkdtemp(prefix="medir-consumo-")
    env = dict(os.environ)
    env.update(
        {
            "XDG_CONFIG_HOME": os.path.join(home, "config"),
            "XDG_STATE_HOME": os.path.join(home, "state"),
            "TERM": "xterm-256color",
            "COLORTERM": "truecolor",
            "LANG": env.get("LANG", "es_ES.UTF-8") if "UTF-8" in env.get("LANG", "") else "C.UTF-8",
        }
    )
    env.pop("TMUX", None)
    blocks = os.path.join(home, "config", "sampler", "blocks")
    os.makedirs(blocks, exist_ok=True)
    config = args.config.replace("\\n", "\n")
    if "ventana-espectro" in args.escenarios.split(","):
        # La ventana del espectro no tiene tecla por defecto: Alt-S.
        binding = 'ventana_espectro = "alt-s"'
        if "[teclas]" in config:
            config = config.replace("[teclas]", "[teclas]\n" + binding, 1)
        else:
            config += "\n[teclas]\n" + binding
    if config:
        with open(os.path.join(home, "config", "sampler", "config.toml"), "w") as f:
            f.write(config + "\n")
    for i in range(args.bloques):
        with open(os.path.join(blocks, f"bloque{i:03}.lua"), "w") as f:
            f.write(
                f"-- nombre: bloque{i:03}\n-- descripción: un bloque de prueba\n-- etiquetas: prueba, ghost\n\n"
                f'track("${{ghost}}", amen:slice_at(${{3}}))\n'
                f'  :steps(". x@0.2 . x@0.1  . x@0.2 . .  . x@0.2 . x@0.1  . . x@0.2 .")\n'
            )
    rows_out = []
    header = (
        f"{'escenario':<13} {'tamaño':>7} {'ui %':>6} {'audio %':>7} {'otros %':>7} "
        f"{'kB/s':>8} {'cuadros/s':>9}  núcleo lento ui/audio"
    )
    bins = args.bin.split(",")
    if len(bins) > 1:
        header = f"{'binario':<28} " + header
    print(header)
    share = lambda v: "-" if v is None else f"{v:.0f} %"
    try:
        for size in args.tamanos.split(","):
            cols, rows = (int(v) for v in size.split("x"))
            for scenario in args.escenarios.split(","):
                # La frecuencia que elige el gobernador cambia con lo demás
                # del sistema: los binarios se alternan y sale la mediana.
                runs = {b: [] for b in bins}
                for _ in range(args.repeticiones):
                    for b in bins:
                        runs[b].append(measure(args, b, scenario, cols, rows, env))
                for b in bins:
                    rs = runs[b]
                    med = lambda key: statistics.median(r[key] for r in rs)
                    r = dict(rs[0])
                    for key in ("ui", "audio", "otros", "total", "proceso", "kB/s", "cuadros/s"):
                        r[key] = med(key)
                    r["bin"] = b
                    rows_out.append(r)
                    label = f"{os.path.relpath(b, ROOT):<28} " if len(bins) > 1 else ""
                    print(
                        f"{label}{r['escenario']:<13} {r['tamano']:>7} {r['ui']:6.1f} {r['audio']:7.1f} {r['otros']:7.1f} "
                        f"{r['kB/s']:8.1f} {r['cuadros/s']:9.1f}  {share(r['lentos_ui'])} / {share(r['lentos_audio'])}"
                        f"  proceso {r['proceso']:.1f}"
                        + (
                            f"  ventana {statistics.median(x['ventana'] for x in rs):.1f} % · "
                            f"{statistics.median(x['ventana kB/s'] for x in rs):.1f} kB/s v."
                            if r.get("ventana") is not None
                            else ""
                        ),
                        flush=True,
                    )
                    if args.hilos:
                        for k, v in sorted(r["hilos"].items()):
                            print(f"    {k:<24} {v:6.2f} %")
    finally:
        shutil.rmtree(home, ignore_errors=True)
    if args.csv:
        with open(args.csv, "w") as f:
            f.write("binario,escenario,tamano,midi,ui,audio,otros,kBps,cuadros\n")
            for r in rows_out:
                f.write(
                    f"{r['bin']},{r['escenario']},{r['tamano']},{int(args.midi)},{r['ui']:.2f},{r['audio']:.2f},{r['otros']:.2f},{r['kB/s']:.2f},{r['cuadros/s']:.2f}\n"
                )


if __name__ == "__main__":
    main()
