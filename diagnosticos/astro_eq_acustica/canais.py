"""Balanço Game/Chat (REF-018) e equalizador no canal Chat (REF-047) do A50, de ouvido.

Cerca de 3 minutos e cinco perguntas de uma tecla. Nada é gravado no headset. Exige a
autorização das bancadas `authorized_astro_pipewire_balance_range` (volumes do sistema,
nunca acima dos atuais) e `authorized_astro_eq_clicks` (bandas do slot em uso, sem
gravar), o Alloy fechado e nenhum outro som no headset.

  canais.py --preparar                          só compila as bancadas, sem headset
  canais.py DIRETORIO_PRIVADO SLOT_EM_USO       executa as duas partes
  canais.py --so-equalizador DIRETORIO SLOT     só a segunda parte
  estalo.py --restaurar DIRETORIO_PRIVADO SLOT_EM_USO
                                                desfaz a segunda parte interrompida
"""
import json, random, shlex, signal, subprocess, sys, time
from pathlib import Path

import estalo

SINKS = {"jogo": estalo.SINK, "chat": estalo.SINK.replace("stereo-game", "stereo-chat")}
BALANCE = "platform::linux::audio::write_bench::authorized_astro_pipewire_balance_range"
HEARD = {"g": "só o grave", "a": "só o agudo", "d": "os dois", "n": "nenhum"}
EXPECTED = {"jogo": "g", "chat": "a"}  # o grave toca no canal Game, o agudo no Chat


def pactl(group):
    output = subprocess.run(["pactl", "--format=json", "list", group],
                            capture_output=True, text=True, check=True).stdout
    return json.loads(output)


def quiet():
    """Outro som no headset seria alterado pelo teste e confundiria quem ouve."""
    ours = {sink["index"] for sink in pactl("sinks") if sink["name"] in SINKS.values()}
    if len(ours) != 2:
        sys.exit("As duas saídas do headset não apareceram no sistema.")
    playing = [stream.get("properties", {}).get("application.name", "?")
               for stream in pactl("sink-inputs") if stream["sink"] in ours and not stream["corked"]]
    if playing:
        sys.exit("Pause o som que está tocando no headset: " + ", ".join(playing))


class Bench:
    def __init__(self, run, log):
        self.run, self.log = run, log

    def ready(self):
        while line := self.run.stdout.readline():
            self.log.write(line), self.log.flush()
            if line.startswith("PRONTO"):
                return
        raise EOFError

    def send(self, command):
        self.run.stdin.write(command + "\n"), self.run.stdin.flush()
        self.ready()


def part(path, run, message, sounds, body, returned, stopped):
    """Executa uma parte; ao sair, por qualquer motivo, a bancada desfaz o que mudou e o
    resultado disso aparece: `returned` se conferiu, `stopped(linhas do registro)` se não."""
    done = False
    with open(path, "w") as log:
        try:
            body(Bench(run, log))
            done = True
        except (KeyboardInterrupt, EOFError, BrokenPipeError):
            pass
        finally:
            estalo.finish(run, log, message)
            for sound in sounds:
                sound.stop()
            signal.signal(signal.SIGINT, signal.default_int_handler)
            if run.returncode:
                print(f"BANCADA INTERROMPIDA, não repita: veja {path}.")
                print(*stopped(path.read_text().splitlines()), sep="\n")
            else:
                print(returned)
    return done and run.returncode == 0


def volumes(lines):
    return ([line for line in lines if line.startswith("VOLUMES")]
            or ["Nenhum volume foi alterado."])


def undo(folder, slot):
    if not (folder / "backup.json").exists():
        return ["O headset não foi alterado."]
    script = Path(estalo.__file__).resolve()
    return ["Para devolver o slot, com o Alloy fechado:",
            "  " + shlex.join(["python3", str(script), "--restaurar", str(folder), slot])]


def balance(folder):
    low = estalo.Sound(folder, sink=SINKS["jogo"], tone=300)
    high = estalo.Sound(folder, sink=SINKS["chat"], tone=1200)
    answers = {}

    def body(bench):
        bench.ready()
        input("\nParte 1, balanço. Dois sons vão tocar, um grave e um agudo, e o teste passa "
              "de um ao outro sozinho.\nEnter para começar. ")
        low.play(), high.play()
        bench.send("percorrer")
        for end in random.sample(sorted(EXPECTED), 2):
            bench.send(end)
            answers[end] = estalo.ask(
                "O que você ouve agora: g (só o grave), a (só o agudo), d (os dois) ou n (nenhum)? ", HEARD)

    run = estalo.start(BALANCE, {"ALLOY_ASTRO_PIPEWIRE_BENCH": "approved-balance-range"})
    done = part(folder / "balanco.log", run, "Devolvendo os volumes.", (low, high), body,
                "Volumes iguais aos do início.", volumes)
    return done, answers


def equalizer(folder, slot):
    sounds = {name: estalo.Sound(folder, sink=sink) for name, sink in SINKS.items()}
    trials = [("jogo", "baixo"), ("chat", "baixo"), ("chat", "nada")]
    answers = {}

    def body(bench):
        bench.ready()
        print("\nParte 2, equalizador. Em cada uma das três vezes, um som toca e pode ou não mudar de "
              "volume no meio.\nIgnore estalos; só o volume importa.")
        for number, (channel, change) in enumerate(random.sample(trials, 3), 1):
            answer = "r"
            while answer == "r":
                input(f"\n{number} de 3. Enter para ouvir. ")
                sounds[channel].play()
                print("  antes ...", end="", flush=True)
                time.sleep(2)
                bench.send(change)
                print(" depois ...", end="", flush=True)
                time.sleep(2)
                sounds[channel].stop()
                bench.send("volta" if change == "baixo" else "nada")
                answer = estalo.ask(" fim\nO volume mudou: s, n ou r (repetir)? ", "snr")
            answers[f"{channel} {change}"] = answer

    # bancada.log e backup.json são os nomes que o estalo.py --restaurar procura.
    run = estalo.bench("approved-comparar", folder, slot)
    done = part(folder / "bancada.log", run, "Devolvendo o slot. Não desligue o headset.",
                sounds.values(), body, "Slots iguais ao backup.", lambda _: undo(folder, slot))
    return done, answers


def balance_verdict(answers):
    if answers == EXPECTED:
        return "Balanço: cada ponta deixou só o canal esperado."
    return "Balanço NÃO confirmado de ouvido: " + "; ".join(
        f"ponta {end}, ouviu {HEARD[answer]}" for end, answer in answers.items())


def equalizer_verdict(answers):
    if answers["jogo baixo"] != "s" or answers["chat nada"] != "n":
        return "Equalizador no Chat: inconclusivo, os controles do teste falharam."
    if answers["chat baixo"] == "s":
        return "Equalizador no Chat: o volume mudou; o equalizador atua também no Chat."
    return "Equalizador no Chat: o volume não mudou; o equalizador atua só no canal Game."


def main(args):
    if args == ["--preparar"]:
        estalo.prepare()
        return 0
    only = args[:1] == ["--so-equalizador"]
    args = args[only:]
    if len(args) != 2 or args[0].startswith("-"):
        sys.exit(__doc__)
    folder, slot = Path(args[0]).resolve(), args[1]
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    estalo.prepare()
    estalo.closed()
    quiet()
    result, verdicts = {}, []
    parts = [("equalizador", lambda: equalizer(folder, slot), equalizer_verdict)]
    if not only:
        parts.insert(0, ("balanco", lambda: balance(folder), balance_verdict))
    for name, run, verdict in parts:
        done, result[name] = run()
        (folder / "respostas.json").write_text(json.dumps(result, indent=1))
        if not done:
            return 1
        verdicts.append(verdict(result[name]))
    print("\n" + "\n".join(verdicts))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
