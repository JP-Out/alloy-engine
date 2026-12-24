"""Ensaio das REFs 012 e 016 no A50: leitura ao abrir e troca de slot após reabrir.

Nada é gravado no headset. A parte 1, de menos de um minuto e sem perguntas, só troca o
slot em uso e o devolve; o som muda de timbre. A parte 2 abre o Alloy Dev só para
leitura e pede para desligar e ligar o headset. Exige a autorização da bancada
`authorized_astro_slot_reopen`, o Alloy fechado, o headset ligado e nenhum slot com
"Não gravado".

  slots.py --preparar                    só compila, sem headset
  slots.py DIRETORIO_PRIVADO             executa as duas partes
  slots.py --so-trocas DIRETORIO         só a primeira parte
  slots.py --so-tela DIRETORIO           só a segunda parte
  slots.py --simular DIRETORIO           a primeira parte com um headset simulado
  slots.py --restaurar DIRETORIO         devolve o slot de uma parte 1 interrompida
"""
import json, os, re, signal, subprocess, sys, time
from pathlib import Path

import estalo

TEST = "platform::linux::discovery::a50_bench::authorized_astro_slot_reopen"
APP = estalo.ROOT / "target/channel-dev/release/alloy-engine"
# Três trocas voltam ao slot inicial; o conflito vem com outro slot em uso.
COMMANDS = ["trocar"] * 4 + ["conflito"] + ["trocar"] * 2


def prepare(app):
    estalo.prepare()
    if app:
        subprocess.run(["npm", "run", "build:dev"], cwd=estalo.ROOT, check=True)


def bench(mode, folder):
    env = os.environ | {"ALLOY_ASTRO_SLOT_BENCH": mode, "ALLOY_ASTRO_REF_RECORD": str(folder)}
    command = ["cargo", "test", "--release", "--locked", "-p", "alloy-engine", TEST, "--",
               "--exact", "--ignored", "--nocapture"]
    # Em outra sessão, nem o Ctrl+C nem o fechamento do terminal chegam à bancada: ela vê
    # só o fim dos pedidos, devolve o slot e termina.
    return subprocess.Popen(command, cwd=estalo.ROOT, env=env, text=True, start_new_session=True,
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)


def switches(folder, mode):
    path, cancelled = folder / "bancada.log", False
    with open(path, "w") as log:
        run = bench(mode, folder)

        def ready():
            while line := run.stdout.readline():
                log.write(line), log.flush()
                if line.startswith("PRONTO"):
                    return True
                if line.startswith(("LEITURA", "TROCA", "CONFLITO")):
                    print("  " + line.strip(), flush=True)
            return False

        print("\nParte 1. Não use o headset nem o botão dele por um minuto.", flush=True)
        try:
            for command in COMMANDS:
                if not ready():
                    break
                time.sleep(1)
                run.stdin.write(command + "\n"), run.stdin.flush()
            else:
                ready()
        except KeyboardInterrupt:
            cancelled = True
        except BrokenPipeError:
            pass
        finally:
            estalo.finish(run, log)
            signal.signal(signal.SIGINT, signal.default_int_handler)
    text = path.read_text()
    if re.search("^CONCLUIDO", text, re.M):
        print("Slots e ajustes iguais ao backup.")
        for reason in re.findall("^FALHOU: .*", text, re.M):
            print(reason)
    elif (folder / "backup.json").exists():
        print(f"BANCADA INTERROMPIDA, não repita: veja {path}.\nPara devolver o slot, com o Alloy "
              f"fechado:\n  python3 {Path(__file__).resolve()} --restaurar {folder}")
    else:
        print(f"O slot não foi alterado. Motivo em {path}.")
    done = text.count("\nTROCA") == 6 and "\nCONFLITO" in text
    if not cancelled:
        print("Parte 1: " + ("passou." if done and run.returncode == 0 else "NÃO passou."))
    return not cancelled and done and run.returncode == 0


def screen(folder):
    """O aplicativo de verdade, sem nenhuma permissão de escrita e com um perfil à parte."""
    profile = folder / "perfil"
    env = {name: value for name, value in os.environ.items() if not name.startswith("ALLOY_")}
    env |= {"ALLOY_ASTRO_HID_READ": "read-only", "ALLOY_ASTRO_EQ_READ": "validation"}
    for name in ("DATA", "CONFIG", "CACHE", "STATE"):
        env[f"XDG_{name}_HOME"] = str(profile / name.lower())
    print("\nParte 2. O Alloy vai abrir, só para leitura. Clique no A50 e no Equalizador.")
    with open(folder / "tela.log", "w") as log:
        app = subprocess.Popen([APP], env=env, stdout=log, stderr=subprocess.STDOUT)
        answers = {}
        try:
            answers["abrir"] = estalo.ask(
                "Os três slots apareceram sozinhos, sem clicar em Ler memória? s ou n: ", "sn")
            print("\nDesligue o headset, espere uns 15 segundos e ligue de novo, com o Equalizador aberto.")
            answers["voltar"] = estalo.ask(
                "Cerca de 15 segundos depois de ligar, os slots estavam lá, sem clicar em nada? s ou n: ", "sn")
        except (KeyboardInterrupt, EOFError):
            print()
        finally:
            closed = app.poll() is not None
            if not closed:
                app.terminate()
                app.wait()
            (folder / "respostas.json").write_text(json.dumps(answers, indent=1))
    if closed:
        print(f"O Alloy fechou antes do fim: veja {folder / 'tela.log'}.")
    passed = not closed and answers == {"abrir": "s", "voltar": "s"}
    print("Parte 2: " + ("passou." if passed else "NÃO passou."))
    return passed


def restore(folder):
    try:
        slot = json.loads((folder / "backup.json").read_text())["eq"]["activeSlot"]
    except FileNotFoundError:
        sys.exit("Sem backup neste diretório: nada a restaurar.")
    return estalo.restore(folder, str(slot))


def main(args):
    if args == ["--preparar"]:
        prepare(app=True)
        return 0
    option = args.pop(0) if args and args[0].startswith("--") else None
    if len(args) != 1 or args[0].startswith("-") or option not in (
            None, "--so-trocas", "--so-tela", "--simular", "--restaurar"):
        sys.exit(__doc__)
    folder = Path(args[0]).resolve()
    if option == "--restaurar":
        return restore(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    prepare(app=option in (None, "--so-tela"))
    if option == "--simular":
        return 0 if switches(folder, "simulado") else 1
    estalo.closed()
    if option != "--so-tela" and not switches(folder, "approved-trocar"):
        return 1
    return 0 if option == "--so-trocas" or screen(folder) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
