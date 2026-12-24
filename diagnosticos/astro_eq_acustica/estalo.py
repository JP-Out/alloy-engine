"""Compara de ouvido os estalos do A50 ao trocar de preset, sem gravar nada no headset.

Em cada rodada, a mesma troca acontece duas vezes, A e B: uma com a ordem de comandos
antiga, outra com a nova, em sorteio. Quem ouve diz em qual estalou menos, e o sorteio
só aparece no fim. Exige a autorização da bancada `authorized_astro_eq_clicks` e o
Alloy fechado.

  estalo.py --preparar                          só compila a bancada, sem headset
  estalo.py DIRETORIO_PRIVADO SLOT_EM_USO [SOM] compara, com um tom ou com esse arquivo
  estalo.py --botao                             estalos do botão do headset, sem HID
  estalo.py --restaurar DIRETORIO_PRIVADO SLOT_EM_USO
                                                desfaz essa comparação interrompida
"""
import array, json, math, os, random, re, signal, subprocess, sys, tempfile, time, wave
from pathlib import Path

RATE = 48000
SINK = "alsa_output.usb-Astro_Gaming_Astro_A50-00.stereo-game"
ROOT = Path(__file__).resolve().parents[2]
TEST = "platform::linux::discovery::a50_bench::authorized_astro_eq_clicks"
ROUNDS = 5


class Sound:
    """Um som contínuo no canal Jogo: ligar e desligar também poderia estalar."""

    def __init__(self, folder, path=None, sink=SINK, tone=500):
        self.path, self.player, self.sink = path or folder / f"tom-{tone}.wav", None, sink
        if not path:
            second = [0.1 * math.sqrt(2) * math.sin(2 * math.pi * tone * n / RATE) for n in range(RATE)]
            pcm = lambda gain: array.array("h", (int(32767 * x * gain(n)) for n, x in enumerate(second)))
            with wave.open(str(self.path), "wb") as file:
                file.setnchannels(1), file.setsampwidth(2), file.setframerate(RATE)
                file.writeframes(pcm(lambda n: min(1, n / RATE * 4)).tobytes())
                file.writeframes(pcm(lambda n: 1).tobytes() * 600)

    def play(self):
        if not self.player or self.player.poll() is not None:
            self.player = subprocess.Popen(["pw-play", "--target", self.sink, str(self.path)])
            time.sleep(1.5)
            if self.player.poll() is not None:
                sys.exit(f"O som não tocou em {self.sink}.")

    def stop(self):
        if self.player and self.player.poll() is None:
            self.player.terminate()
            self.player.wait()


def bench(mode, folder, slot):
    return start(TEST, {
        "ALLOY_ASTRO_CLICK_BENCH": mode,
        "ALLOY_ASTRO_EQ_ORIGINAL_SLOT": slot,
        "ALLOY_ASTRO_REF_RECORD": str(folder),
    })


def start(test, variables):
    env = os.environ | variables
    command = ["cargo", "test", "--release", "--locked", "-p", "alloy-engine", test, "--",
               "--exact", "--ignored", "--nocapture"]
    # Em outra sessão, o Ctrl+C do terminal não chega ao cargo nem à bancada.
    return subprocess.Popen(command, cwd=ROOT, env=env, text=True, start_new_session=True,
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)


def finish(run, log, message="Devolvendo o slot. Não desligue o headset."):
    """Sem mais pedidos, a bancada devolve o slot e termina; matá-la cortaria uma escrita."""
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    print("\n" + message, flush=True)
    try:
        run.stdin.close()
    except BrokenPipeError:
        pass
    for line in run.stdout:
        log.write(line), log.flush()
    run.wait()


def prepare():
    subprocess.run(["cargo", "test", "--release", "--locked", "-p", "alloy-engine", "--no-run"],
                   cwd=ROOT, check=True)


def closed():
    names = subprocess.run(["ps", "-eo", "comm="], capture_output=True, text=True, check=True).stdout
    if any(name.startswith("alloy") for name in names.split()):
        sys.exit("Feche o Alloy, também na bandeja.")


def ask(question, answers):
    while True:
        answer = input(question).strip().lower()
        if answer in answers:
            return answer


def compare(folder, slot, song=None):
    if song and not song.is_file():
        sys.exit(f"Arquivo de som não encontrado: {song}")
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    sound = Sound(folder, song)
    prepare()
    closed()
    rounds, cancelled = [], False
    with open(folder / "bancada.log", "w") as log:
        run = bench("approved-comparar", folder, slot)

        def ready():
            while line := run.stdout.readline():
                log.write(line), log.flush()
                if line.startswith("PRONTO"):
                    return True
            return False

        def rounds_until_the_end():
            if not ready():
                return
            print(f"\n{ROUNDS} rodadas. Em cada uma, o preset muda e volta em A, e de novo em B.\n"
                  "O volume e o timbre do som mudam; preste atenção só nos estalos.")
            for number in range(1, ROUNDS + 1):
                order = random.sample(["antes", "novo"], 2)
                answer = "r"
                while answer == "r":
                    input(f"\nRodada {number} de {ROUNDS}. Enter para ouvir. ")
                    sound.play()
                    for letter, kind in zip("AB", order):
                        print(f"  {letter} ...", end="", flush=True)
                        run.stdin.write(kind + "\n"), run.stdin.flush()
                        if not ready():
                            return
                        print(" fim", flush=True)
                        time.sleep(1)
                    answer = ask("Estalou menos em: a, b, i (igual), n (nenhum estalou) ou r (repetir)? ",
                                 "a b i n r".split())
                rounds.append({"A": order[0], "B": order[1], "resposta": answer})

        try:
            rounds_until_the_end()
        except (KeyboardInterrupt, EOFError):
            cancelled = True
        finally:
            finish(run, log)
            sound.stop()
            (folder / "respostas.json").write_text(json.dumps(rounds, indent=1))
    if run.returncode:
        changed = (folder / "backup.json").exists()
        print("BANCADA INTERROMPIDA: veja bancada.log. " +
              ("Não repita; use --restaurar." if changed else "O headset não foi alterado."))
        return False
    print("Slots iguais ao backup.")
    if not cancelled:
        show(rounds)
    return not cancelled


def show(rounds):
    names = {"antes": "ordem antiga", "novo": "ordem nova"}
    print("\nRodada  A             B             Estalou menos")
    counts = {}
    for number, entry in enumerate(rounds, 1):
        answer = entry["resposta"]
        chosen = {"i": "igual", "n": "nenhum estalou"}.get(answer) or names[entry[answer.upper()]]
        counts[chosen] = counts.get(chosen, 0) + 1
        print(f"{number:6}  {names[entry['A']]:12}  {names[entry['B']]:12}  {chosen}")
    print("\nTotal: " + "; ".join(f"{name}, {count}" for name, count in counts.items()) + ".")
    if len(rounds) in (counts.get("ordem nova"), counts.get("ordem antiga")):
        print(f"Por acaso, uma escolha unânime como esta sairia 1 vez em {2 ** (len(rounds) - 1)}.")
    else:
        print("A diferença entre as ordens não fica comprovada.")


def button():
    closed()
    with tempfile.TemporaryDirectory() as folder:
        sound = Sound(Path(folder))
        answers = []
        try:
            for name in ("com o tom", "em silêncio"):
                if not answers:
                    sound.play()
                print(f"\nAgora {name}: aperte o botão de equalização até voltar ao slot inicial.")
                answers.append(ask("Estalou? s ou n: ", "sn"))
                sound.stop()
        finally:
            sound.stop()
    print("\nBotão com o tom: {}. Em silêncio: {}.".format(
        *("estalou" if answer == "s" else "não estalou" for answer in answers)))
    return 0


def restore(folder, slot):
    log = folder / "bancada.log"
    if not (folder / "backup.json").is_file() or not log.is_file():
        sys.exit("Sem backup de uma comparação neste diretório: nada a restaurar.")
    if re.search(r"^(CONCLUIDO|RESTAURADO)", log.read_text(), re.M):
        sys.exit("Esta comparação já devolveu os slots: nada a restaurar.")
    closed()
    with open(log, "a") as file:
        run = bench("approved-restaurar", folder, slot)
        finish(run, file)
    print("RESTAURAÇÃO INTERROMPIDA: veja bancada.log." if run.returncode
          else "Restaurado: slots iguais aos gravados.")
    return run.returncode


def main(args):
    if args == ["--preparar"]:
        prepare()
        return 0
    if args == ["--botao"]:
        return button()
    if len(args) == 3 and args[0] == "--restaurar":
        return restore(Path(args[1]).resolve(), args[2])
    if len(args) in (2, 3) and not args[0].startswith("-"):
        return 0 if compare(Path(args[0]).resolve(), args[1], *(Path(a).resolve() for a in args[2:])) else 1
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
