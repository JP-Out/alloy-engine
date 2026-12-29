"""Compara de ouvido o estalo do A50 ao trocar de slot com e sem o volume Game baixo.

REF-090. Em cada rodada, o Alloy passa pelos três slots e volta ao inicial, duas vezes, A
e B: uma como na v0.5.0, outra baixando o volume Game durante cada troca, em sorteio.
Quem ouve diz em qual estalou menos, e o sorteio só aparece no fim. Nada é gravado no
headset. Exige a autorização da bancada `authorized_astro_slot_clicks`, o Alloy fechado, o
headset ligado e nenhum slot com "Não gravado".

  troca.py --preparar                   só compila, sem headset
  troca.py DIRETORIO_PRIVADO [SOM]      compara, com um tom ou com esse arquivo
  troca.py --restaurar DIRETORIO        devolve o volume e o slot de uma comparação cortada
  troca.py --ensaio DIRETORIO [SOM]     a comparação com headset e saídas de mentira
"""
import json, os, random, re, signal, subprocess, sys, time
from pathlib import Path

import estalo

TEST = "platform::linux::discovery::a50_bench::authorized_astro_slot_clicks"
NAMES = {"comum": "como hoje", "silenciar": "com pausa"}
SWITCHES = 3


def bench(mode, folder):
    return estalo.start(TEST, {"ALLOY_ASTRO_SWITCH_BENCH": mode, "ALLOY_ASTRO_REF_RECORD": str(folder)})


class IsolatedSound(estalo.Sound):
    """O PipeWire do ensaio não tem o WirePlumber: isto abre e liga as portas e grava a saída Game."""

    FORMAT = ("format: { mediaType: audio, mediaSubtype: raw, format: F32P, rate: 48000, "
              "channels: 2, position: [ FL, FR ] }")

    def play(self):
        if self.player:
            return
        self.player = subprocess.Popen(["pw-play", "--target", "0", str(self.path)])
        self.record = subprocess.Popen(["pw-record", "--target", "0", "--channels", "2",
                                        str(self.path.with_name("ouvido.wav"))])
        time.sleep(1)
        listing = subprocess.run(["pw-cli", "ls", "Node"], capture_output=True, text=True, check=True).stdout
        nodes = {name: number for number, name in re.findall(r'id (\d+), [^\n]*(?:\n(?!\tid )[^\n]*)*?node\.name = "([^"]+)"', listing)}
        for name, ports in (("stereo-game", "direction: Input, mode: dsp, monitor: true"),
                            ("pw-play", "direction: Output, mode: dsp"),
                            ("pw-record", "direction: Input, mode: dsp")):
            subprocess.run(["pw-cli", "set-param", nodes[name], "PortConfig", f"{{ {ports}, {self.FORMAT} }}"],
                           stdout=subprocess.DEVNULL, check=True)
        time.sleep(0.5)
        for side in ("FL", "FR"):
            for pair in ((f"pw-play:output_{side}", f"stereo-game:playback_{side}"),
                         (f"stereo-game:monitor_{side}", f"pw-record:input_{side}")):
                subprocess.run(["pw-link", *pair], check=True)

    def stop(self):
        if self.player:
            self.record.send_signal(signal.SIGINT)
            self.record.wait()
        super().stop()


def compare(folder, song, rehearsal):
    if song and not song.is_file():
        sys.exit(f"Arquivo de som não encontrado: {song}")
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    sound = (IsolatedSound if rehearsal else estalo.Sound)(folder, song)
    if not rehearsal:
        estalo.prepare()
        estalo.closed()
    rounds, pause, cancelled = [], None, False
    path = folder / "bancada.log"
    with open(path, "w") as log:
        run = bench("ensaio" if rehearsal else "approved-comparar", folder)

        def ready():
            while line := run.stdout.readline():
                log.write(line), log.flush()
                if line.startswith("PRONTO"):
                    return True
            return False

        def rounds_until_the_end():
            if not ready():
                return
            print(f"\n{estalo.ROUNDS} rodadas. Em cada uma, A troca de slot três vezes, e B também.\n"
                  "O timbre muda, e em um dos dois o som some por um instante em cada troca.\n"
                  "Preste atenção só nos estalos.")
            for number in range(1, estalo.ROUNDS + 1):
                order = random.sample(list(NAMES), 2)
                answer = "r"
                while answer == "r":
                    input(f"\nRodada {number} de {estalo.ROUNDS}. Enter para ouvir. ")
                    sound.play()
                    for letter, kind in zip("AB", order):
                        print(f"  {letter} ...", end="", flush=True)
                        for _ in range(SWITCHES):
                            run.stdin.write(kind + "\n"), run.stdin.flush()
                            if not ready():
                                return
                        print(" fim", flush=True)
                        time.sleep(1)
                    answer = estalo.ask(
                        "Estalou menos em: a, b, i (igual), n (nenhum estalou) ou r (repetir)? ", "a b i n r".split())
                rounds.append({"A": order[0], "B": order[1], "resposta": answer})
            nonlocal pause
            pause = estalo.ask("\nA pausa no som em cada troca é aceitável no uso normal? s ou n: ", "sn")

        try:
            rounds_until_the_end()
        except (KeyboardInterrupt, EOFError):
            cancelled = True
        except BrokenPipeError:
            pass
        finally:
            estalo.finish(run, log)
            sound.stop()
            (folder / "respostas.json").write_text(json.dumps({"rodadas": rounds, "pausa": pause}, indent=1))
    text = path.read_text()
    for reason in re.findall("^FALHOU: .*", text, re.M):
        print(reason)
    if re.search("^CONCLUIDO", text, re.M):
        print("Slots iguais ao backup.")
    elif (folder / "backup.json").exists():
        print(f"BANCADA INTERROMPIDA, não repita: veja {path}.\nPara devolver o volume e o slot, com o Alloy "
              f"fechado:\n  python3 {Path(__file__).resolve()} --restaurar {folder}")
    else:
        print(f"O slot não foi alterado. Motivo em {path}.")
    if run.returncode or cancelled or len(rounds) < estalo.ROUNDS:
        print("Comparação incompleta.")
        return False
    show(rounds, pause)
    return True


def show(rounds, pause):
    print("\nRodada  A            B            Estalou menos")
    counts = {}
    for number, entry in enumerate(rounds, 1):
        answer = entry["resposta"]
        chosen = {"i": "igual", "n": "nenhum estalou"}.get(answer) or NAMES[entry[answer.upper()]]
        counts[chosen] = counts.get(chosen, 0) + 1
        print(f"{number:6}  {NAMES[entry['A']]:11}  {NAMES[entry['B']]:11}  {chosen}")
    print("\nTotal: " + "; ".join(f"{name}, {count}" for name, count in counts.items()) + ".")
    less = counts.get(NAMES["silenciar"]) == len(rounds)
    print("Pausa no som: " + ("aceita." if pause == "s" else "NÃO aceita."))
    print("REF-090: " + ("entra na versão." if less and pause == "s" else
                         "NÃO entra: exige a pausa escolhida em todas as rodadas e aceita."))


def restore(folder):
    try:
        slot = json.loads((folder / "backup.json").read_text())["eq"]["activeSlot"]
    except FileNotFoundError:
        sys.exit("Sem backup neste diretório: nada a restaurar.")
    estalo.closed()
    # A bancada cortada deixa em volume.json o que ainda deve; abrir de novo devolve.
    run = bench("approved-volume", folder)
    output = run.communicate()[0]
    (folder / "volume.log").write_text(output)
    volume = re.search("^VOLUME (.*)", output, re.M)
    print(f"Volume Game no computador: {volume[1]}." if volume else f"Volume não lido: veja {folder / 'volume.log'}.")
    if re.search("^CONCLUIDO", (folder / "bancada.log").read_text(), re.M):
        print("O slot já tinha voltado.")
        return 0 if volume else 1
    return estalo.restore(folder, str(slot)) or (0 if volume else 1)


def main(args):
    if args == ["--preparar"]:
        estalo.prepare()
        return 0
    option = args.pop(0) if args and args[0].startswith("--") else None
    if option not in (None, "--restaurar", "--ensaio") or not 1 <= len(args) <= (1 if option == "--restaurar" else 2):
        sys.exit(__doc__)
    folder, *song = (Path(arg).resolve() for arg in args)
    if option == "--restaurar":
        return restore(folder)
    if option == "--ensaio" and os.environ.get("PIPEWIRE_REMOTE") != "alloy-test":
        sys.exit("O ensaio roda dentro de diagnosticos/astro-reconexao/ensaio.sh.")
    return 0 if compare(folder, *(song or [None]), option == "--ensaio") else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
