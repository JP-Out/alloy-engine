"""Mede os estalos do A50 quando o equalizador muda, sem gravar nada no headset.

Toca um tom no canal Jogo e grava pelo microfone do headset, com a concha encostada
nele, enquanto a bancada `authorized_astro_eq_clicks` muda as bandas do slot em uso e
troca de slot. Exige a autorização da bancada e o Alloy fechado.

  estalo.py DIRETORIO_PRIVADO SLOT_EM_USO SLOT_DE_PASSAGEM   mede e mostra a tabela
  estalo.py --preparar                                       só compila a bancada
  estalo.py --tom                                            30 s de tom, sem HID, para o botão
  estalo.py --restaurar DIRETORIO_PRIVADO SLOT_EM_USO SLOT_DE_PASSAGEM
                                                             desfaz essa medição interrompida
  estalo.py --analisar DIRETORIO_PRIVADO                     refaz a tabela
"""
import json, os, re, signal, subprocess, sys, tempfile, time, wave
from pathlib import Path

import numpy as np

RATE, REC_RATE = 48000, 16000
NODE = "usb-Astro_Gaming_Astro_A50-00"
ROOT = Path(__file__).resolve().parents[2]
TEST = "platform::linux::discovery::a50_bench::authorized_astro_eq_clicks"
CLICKS = (1.0, 2.0)  # estalos conhecidos, no início de cada som
LIMIT = 420  # segundos de cada som


def sound(path, tone, seconds=LIMIT):
    t = np.arange(RATE * seconds) / RATE
    x = 0.1 * np.sqrt(2) * np.sin(2 * np.pi * 500 * t) if tone else np.zeros(t.size)
    x[: RATE // 5] *= np.linspace(0, 1, RATE // 5)
    for at in CLICKS:
        x[int(at * RATE) : int(at * RATE) + 24] += 0.05
    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2), w.setsampwidth(2), w.setframerate(RATE)
        w.writeframes(np.repeat(pcm, 2).tobytes())


def level(x):
    """Energia acima de 1,5 kHz, longe do tom, em quadros de 4 ms (dB)."""
    n, hop = 256, 64
    frames = np.lib.stride_tricks.sliding_window_view(x, n)[::hop]
    spectrum = np.abs(np.fft.rfft(frames * np.hanning(n).astype(np.float32), axis=1)) ** 2
    band = np.fft.rfftfreq(n, 1 / REC_RATE) > 1500
    return 10 * np.log10(spectrum[:, band].sum(axis=1) + 1e-14), hop / REC_RATE


def analyse(folder):
    info = json.loads((folder / "tempos.json").read_text())
    with wave.open(str(folder / "gravacao.wav")) as w:
        x = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32) / 32768
    db, step = level(x)
    lines = (folder / "bancada.log").read_text().splitlines()
    marks = []
    for line in lines:
        found = re.match(r"MARCA (\d+) (\d+) (.*) \| ", line)
        if found:
            marks.append((int(found[1]) / 1000, int(found[2]) / 1000, found[3]))

    def window(begin, end):
        a, b = (max(0, int((t - info["gravacao"]) / step)) for t in (begin, end))
        return db[a:b]

    def pulses(part, limit):
        over = np.flatnonzero(part > limit)
        return 0 if not over.size else 1 + int((np.diff(over) * step > 0.03).sum())

    phases = list(info["fases"].items())
    for (phase, begin), (_, end) in zip(phases, phases[1:]):
        whole = window(begin + 3, end)
        if not whole.size:
            sys.exit(f"A gravação não cobre a fase {phase}.")
        floor = np.median(whole)
        # Um estalo passa do maior ruído de um trecho sem nenhum comando.
        quiet = window(begin + 3.2, begin + 4.8)
        limit = quiet.max() + 3
        # Os estalos conhecidos saem do som, com o atraso do sistema e do headset.
        known = window(begin + CLICKS[0] - 0.1, begin + 2.8)
        heard = pulses(known, limit)
        print(f"\nFase {phase}: fundo {floor:.0f} dB; estalos conhecidos captados: {heard} de 2"
              f" (pico {known.max() - floor:+.0f} dB)")
        if heard < 2:
            print("  Detecção não comprovada: ausência de estalo nesta fase não vale como resultado.")
        print(f"  {'evento':26} {'vezes':>5} {'com estalo':>10} {'pico mediano':>12} {'estalos':>8} {'duração':>8}")
        print(f"  {'sem comando (controle)':26} {1:5} {'—':>10} {quiet.max() - floor:+9.0f} dB")
        groups = {}
        inside = [mark for mark in marks if begin <= mark[0] < end and mark[2] != "preparo"]
        for mark in inside:
            preset = mark[2].startswith("preset")
            # Uma troca de preset é um evento só; nos outros, cada comando.
            key = mark[2] if preset else (mark[2], mark[0])
            groups.setdefault(key, []).append(mark)
        table = {}
        for key, sent in groups.items():
            name = " ".join(key.split()[:2]) if isinstance(key, str) else key[0]
            part = window(sent[0][0], sent[-1][1] + 0.6)
            table.setdefault(name, []).append(
                (part.max() - floor, pulses(part, limit), sent[-1][1] - sent[0][0], len(sent)))
        for name, rows in table.items():
            peak, count, spread, _ = np.array(rows, float).T
            print(f"  {name:26} {len(rows):5} {int((count > 0).sum()):10} {np.median(peak):+9.0f} dB"
                  f" {np.mean(count):8.1f} {np.median(spread) * 1000:5.0f} ms")
    done = any(line.startswith("CONCLUIDO") for line in lines)
    print("\n" + ("Slots iguais ao backup." if done else "BANCADA INTERROMPIDA: conferir bancada.log e usar --restaurar."))
    return done


def bench(mode, slots, folder):
    env = os.environ | {
        "ALLOY_ASTRO_CLICK_BENCH": mode,
        "ALLOY_ASTRO_EQ_ORIGINAL_SLOT": slots[0],
        "ALLOY_ASTRO_EQ_SLOT": slots[1],
        "ALLOY_ASTRO_REF_RECORD": str(folder),
    }
    command = ["cargo", "test", "--release", "--locked", "-p", "alloy-engine", TEST, "--",
               "--exact", "--ignored", "--nocapture"]
    # Em outra sessão, o Ctrl+C do terminal não chega ao cargo nem à bancada.
    return subprocess.Popen(command, cwd=ROOT, env=env, text=True, start_new_session=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)


def follow(run, log, show, silence=lambda: None):
    """Acompanha a bancada até ela terminar sozinha; devolve se o Ctrl+C foi usado."""
    def lines():
        for line in run.stdout:
            log.write(line), log.flush()
            yield line

    try:
        for line in lines():
            show(line)
        run.wait()
        return False
    except BaseException as error:
        # Parar a bancada poderia cortar uma escrita: ela termina e devolve o slot.
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        silence()
        print("\nEsperando a bancada terminar e devolver o slot. Pode levar alguns minutos;"
              " não feche o terminal nem desligue o headset.", flush=True)
        for line in lines():
            print("." if line.startswith("MARCA ") else "", end="", flush=True)
        run.wait()
        print()
        if not isinstance(error, KeyboardInterrupt):
            raise
        return True


def prepare():
    subprocess.run(["cargo", "test", "--release", "--locked", "-p", "alloy-engine", "--no-run"],
                   cwd=ROOT, check=True)


def closed():
    names = subprocess.run(["ps", "-eo", "comm="], capture_output=True, text=True, check=True).stdout
    if any(name.startswith("alloy") for name in names.split()):
        sys.exit("Feche o Alloy, também na bandeja.")


def stop(process):
    if process and process.poll() is None:
        process.send_signal(signal.SIGINT)
        try:
            process.wait(5)
        except subprocess.TimeoutExpired:
            process.kill()


def measure(folder, slots):
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    sound(folder / "tom.wav", True), sound(folder / "silencio.wav", False)
    prepare()
    closed()
    times = {"fases": {}}
    recording = playing = run = None
    try:
        times["gravacao"] = time.time()
        recording = subprocess.Popen(
            ["pw-record", "--target", f"alsa_input.{NODE}.mono-chat", "--rate", str(REC_RATE),
             "--channels", "1", "--format", "s16", str(folder / "gravacao.wav")])
        time.sleep(1)
        run = bench("approved-medir", slots, folder)

        def show(line):
            nonlocal playing
            if line.startswith("FASE "):
                phase = line.split()[1]
                stop(playing)
                times["fases"][phase] = time.time()
                if phase != "fim":
                    playing = subprocess.Popen(
                        ["pw-play", "--target", f"alsa_output.{NODE}.stereo-game",
                         str(folder / f"{phase}.wav")])
            elif not line.startswith("MARCA "):
                print(line, end="")

        with open(folder / "bancada.log", "w") as log:
            interrupted = follow(run, log, show, lambda: (stop(playing), stop(recording)))
    finally:
        stop(playing), stop(recording)
        times["fases"].setdefault("fim", time.time())
        (folder / "tempos.json").write_text(json.dumps(times))
    if run.returncode and not (folder / "backup.json").exists():
        sys.exit("A bancada parou antes de mudar o headset: veja bancada.log. Nada a restaurar.")
    if run.returncode:
        print("BANCADA INTERROMPIDA: veja bancada.log, não repita e use --restaurar.")
    elif interrupted:
        print("Medição cancelada. Slots iguais ao backup.")
    if interrupted:
        return False
    return analyse(folder) and run.returncode == 0


def restore(folder, slots):
    log = folder / "bancada.log"
    if not (folder / "backup.json").is_file() or not log.is_file():
        sys.exit("Sem backup de uma medição neste diretório: nada a restaurar.")
    if re.search(r"^(CONCLUIDO|RESTAURADO)", log.read_text(), re.M):
        sys.exit("Esta medição já devolveu os slots: nada a restaurar.")
    closed()
    run = bench("approved-restaurar", slots, folder)
    with open(log, "a") as file:
        follow(run, file, lambda line: print(line, end=""))
    return run.returncode


def main(args):
    if args == ["--preparar"]:
        prepare()
        return 0
    if args == ["--tom"]:
        closed()
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "tom.wav"
            sound(path, True, 30)
            return subprocess.run(
                ["pw-play", "--target", f"alsa_output.{NODE}.stereo-game", str(path)]).returncode
    if len(args) == 2 and args[0] == "--analisar":
        return 0 if analyse(Path(args[1])) else 1
    if len(args) == 4 and args[0] == "--restaurar":
        return restore(Path(args[1]).resolve(), args[2:])
    if len(args) == 3 and not args[0].startswith("-"):
        return 0 if measure(Path(args[0]).resolve(), args[1:]) else 1
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
