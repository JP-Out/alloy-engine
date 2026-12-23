"""Roteiro automático dos efeitos do VATA PRO (REF-037 e REF-041).

Percorre um efeito por vez e, em cada um, seleciona, varia brilho, velocidade,
direção e cor (só o que o configurador oficial oferece para ele), relê o teclado
depois de cada escrita e faz uma pergunta no fim. O estado original é guardado
em disco antes da primeira escrita e devolvido ao sair, também com Ctrl+C.

Sem argumentos, só confere os relatórios e a lógica com um teclado falso.
`--executar` escreve no teclado e exige autorização: a seleção de efeito, e
possivelmente os demais campos, ficam na memória do aparelho. Rode com o Alloy
fechado e com o grupo que acessa a interface de controle:

    sudo -g alloy-hid python3 efeitos_vata.py --executar corrida
    sudo -g alloy-hid python3 efeitos_vata.py --executar catalogo

`catalogo` continua de onde parou. Nada aqui toca paleta, teclas ou macros.
"""
import argparse
import contextlib
import fcntl
import json
import os
from pathlib import Path
import select
import signal
import sys
import termios
import time
import tty

sys.path.insert(0, str(Path(__file__).resolve().parent))
from leitura_vata import exchange, locate_vata
from hid_probe import open_hid

EFFECT, BRIGHTNESS, SPEED, DIRECTION, FLAG, COLOR = 0, 1, 2, 3, 4, 5
RECORDS = (0, 42, 84)
UP_DOWN, LEFT_RIGHT, SPREAD = (
    ("PARA CIMA", "PARA BAIXO"), ("PARA A ESQUERDA", "PARA A DIREITA"),
    ("ESPALHANDO", "CONVERGINDO"))
# Nomes e controles de MATRIZ_EFEITOS.md. V: velocidade; C: cor.
EFFECTS = {
    12: ("Corrida das Sombras", "V", UP_DOWN),
    1: ("Corredor", "C", None),
    2: ("A Nuvem", "VC", LEFT_RIGHT),
    3: ("Lâmina Veloz", "VC", LEFT_RIGHT),
    5: ("Respiração", "VC", None),
    7: ("Reativo", "VC", None),
    8: ("Ondular", "VC", None),
    9: ("Reativo (horizontal)", "VC", None),
    10: ("Florescer Gélido", "VC", None),
    11: ("Rainbow", "V", None),
    13: ("Tornado", "VC", None),
    14: ("Recarregar", "VC", None),
    15: ("A Matrix", "VC", None),
    16: ("Passagem Dupla", "C", None),
    17: ("Surmount", "", None),
    18: ("Vulto do Espectro", "", SPREAD),
    20: ("Customizável", "", None),
}
CATALOG = tuple(mode for mode in EFFECTS if mode != 12)
# Tabela de brilho do firmware 0105: níveis 0 a 5.
LEVELS = range(6)
RED, BLUE = b"\xff\x00\x00", b"\x00\x00\xff"
GAP = 0.3  # Intervalo mínimo entre transações.
MAX_WRITES = 400


class Stop(Exception):
    """Encerramento pedido por quem está testando."""


def report(command, offset=0, data=b""):
    """Só consultas `03`/`05` e a transação `01 → 06 → 02` do slot 0."""
    ok = {
        1: offset == 0 and not data, 2: offset == 0 and not data,
        3: offset == 0 and data == 44, 5: offset in RECORDS and data == 42,
        6: (offset, len(data) if isinstance(data, bytes) else 0) in
           {(EFFECT, 1), (BRIGHTNESS, 1), (SPEED, 1), (DIRECTION, 1), (FLAG, 1), (COLOR, 3)},
    }.get(command, False)
    if not ok:
        raise ValueError("Relatório fora do escopo do ensaio.")
    packet = bytearray(64)
    packet[0], packet[3] = 4, command
    packet[4] = data if isinstance(data, int) else len(data)
    packet[5:7] = offset.to_bytes(2, "little")
    if isinstance(data, bytes):
        packet[8:8 + len(data)] = data
    packet[1:3] = sum(packet[3:]).to_bytes(2, "little")
    return bytes(packet)


class Keyboard:
    """Troca relatórios por `transfer(pedido) -> resposta` e confere cada passo."""

    def __init__(self, transfer, sleep=time.sleep):
        self.transfer, self.sleep, self.writes = transfer, sleep, 0

    def ask(self, *arguments):
        packet = report(*arguments)
        reply = self.transfer(packet)
        if len(reply) != 64 or reply[:7] != packet[:7]:
            raise RuntimeError("Resposta diferente do pedido.")
        if reply[7]:
            raise RuntimeError(f"Comando 0x{packet[3]:02x} com status 0x{reply[7]:02x}.")
        return bytes(reply[8:])

    def read(self):
        if self.ask(3, 0, 44)[10] != 0:
            raise RuntimeError("O ensaio exige o perfil 1 (slot 0) ativo.")
        return tuple(self.ask(5, offset, 42)[:42] for offset in RECORDS)

    def write(self, *fields):
        """Grava `(offset, bytes)` numa transação e devolve o estado relido."""
        if self.writes >= MAX_WRITES:
            raise RuntimeError("Limite de escritas do ensaio atingido.")
        before = self.read()
        record = bytearray(before[0])
        for offset, data in fields:
            record[offset:offset + len(data)] = data
        self.writes += 1
        self.ask(1)
        try:
            for offset, data in fields:
                self.ask(6, offset, data)
        finally:
            self.sleep(0.010)
            self.ask(2)
        after = self.read()
        self.sleep(GAP)
        if after != (bytes(record), *before[1:]):
            raise RuntimeError(
                f"Releitura diferente do pedido: {after[0].hex(' ')} "
                f"em vez de {bytes(record).hex(' ')}.")
        return after

    def restore(self, original):
        """Devolve os oito campos conhecidos. Nunca escreve fora deles."""
        current = self.read()
        if current[0][8:] != original[0][8:] or current[1:] != original[1:]:
            raise RuntimeError("Mudou algo fora dos campos do ensaio. Nada mais foi escrito.")
        fields = [(offset, original[0][offset:offset + size])
                  for offset, size in ((EFFECT, 1), (BRIGHTNESS, 1), (SPEED, 1),
                                       (DIRECTION, 1), (FLAG, 1), (COLOR, 3))
                  if current[0][offset:offset + size] != original[0][offset:offset + size]]
        if fields:
            self.writes = min(self.writes, MAX_WRITES - 1)
            self.write(*fields)
        if self.read() != original:
            raise RuntimeError("A releitura final difere do estado original.")


class Person:
    """Tela e respostas de quem olha o teclado."""

    def say(self, text):
        print(text, flush=True)

    def choose(self, text, options):
        self.say(text)
        fd = sys.stdin.fileno()
        previous = termios.tcgetattr(fd)
        try:
            tty.setcbreak(fd)
            # As teclas apertadas para ver o efeito reagir não são respostas.
            termios.tcflush(fd, termios.TCIFLUSH)
            while True:
                select.select([fd], [], [])
                key = os.read(fd, 1).decode("ascii", "ignore").lower()
                if key in ("\r", "\n"):
                    key = "\n"
                if key and key in options:
                    return key
        finally:
            termios.tcsetattr(fd, termios.TCSADRAIN, previous)


def tour(keyboard, person, mode, wait):
    """Uma volta completa num efeito. Devolve o que foi escrito e relido."""
    name, controls, directions = EFFECTS[mode]
    done = {"brilho": [], "velocidade": [], "direcao": [], "cor": []}
    person.say(f"\n=== {name} ===\nOlhe o teclado. Pode apertar letras para ver se ele reage.")
    first = keyboard.read()[0]
    base = [(EFFECT, bytes((mode,)))] if first[EFFECT] != mode else []
    # Ponto de partida igual para todos: brilho 5 e velocidade 3.
    base += [(offset, bytes((value,))) for offset, value in ((BRIGHTNESS, 5), (SPEED, 3))
             if first[offset] != value]
    if base:
        keyboard.write(*base)
    if mode == 20:
        person.say("Este usa as cores gravadas por tecla. Se tudo ficar apagado, responda p.")
    wait(5)
    person.say("Brilho: apaga e sobe em cinco passos.")
    for level in LEVELS:
        keyboard.write((BRIGHTNESS, bytes((level,))))
        done["brilho"].append(level)
        wait(1.6 if level == 0 else 0.7)
    if "V" in controls:
        for value in LEVELS:
            keyboard.write((SPEED, bytes((value,))))
            done["velocidade"].append(value)
            if value in (0, 5):
                person.say(f"Velocidade {'A' if value == 0 else 'B'}.")
                wait(5)
        keyboard.write((SPEED, b"\x03"))
    if directions:
        for value, label in zip((0xFF, 0x00), directions):
            if keyboard.read()[0][DIRECTION] != value:
                keyboard.write((DIRECTION, bytes((value,))))
            done["direcao"].append(value)
            person.say(f"Direção: deve ir {label}.")
            wait(5)
    if "C" in controls:
        for color, label in ((RED, "vermelho"), (BLUE, "azul")):
            keyboard.write((FLAG, b"\x00"), (COLOR, color))
            done["cor"].append(color.hex())
            person.say(f"Cor: deve ficar {label}.")
            wait(3)
    return done


def judge(person, mode):
    """Uma pergunta quando tudo deu certo; as demais só se algo falhou."""
    _, controls, directions = EFFECTS[mode]
    answer = {}
    if "V" in controls:
        key = person.choose("Qual velocidade foi mais RÁPIDA?  1 = A   2 = B   0 = iguais", "120")
        answer["mais_rapida"] = {"1": 0, "2": 5, "0": None}[key]
    key = person.choose("O resto fez o que a tela disse?  Enter = sim   n = não   "
                        "r = repetir   p = pular   q = parar", "\nnrpq")
    if key == "q":
        raise Stop
    if key in "rp":
        return key, answer
    answer["ok"] = key == "\n"
    if key == "n":
        for field, label in (("brilho", "brilho"),
                             ("direcao", "direção" if directions else None),
                             ("cor", "cor" if "C" in controls else None)):
            if label:
                answer[field] = person.choose(f"  {label} funcionou?  s / n", "sn") == "s"
    return "ok", answer


def save(path, data):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2, ensure_ascii=False))
    os.replace(temporary, path)


def session(keyboard, person, modes, folder, wait=time.sleep):
    """Guarda o original, percorre os efeitos e devolve o original no fim."""
    original = keyboard.read()
    folder.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    save(folder / f"antes-{stamp}.json", {"registros": [data.hex() for data in original]})
    results_path = folder / "efeitos.json"
    results = json.loads(results_path.read_text()) if results_path.exists() else {}
    pending = [mode for mode in modes if str(mode) not in results] or list(modes)
    error = None
    try:
        for index, mode in enumerate(pending, 1):
            person.say(f"\n[{index} de {len(pending)}]")
            while True:
                done = tour(keyboard, person, mode, wait)
                decision, answer = judge(person, mode)
                if decision != "r":
                    break
            if decision == "ok":
                results[str(mode)] = {"efeito": EFFECTS[mode][0], "escrito_e_relido": done,
                                      "visto": answer, "quando": stamp}
                save(results_path, results)
    except (Stop, KeyboardInterrupt):
        person.say("Parando.")
    except (OSError, RuntimeError) as failure:
        error = failure
    # A devolução não pode ser interrompida por um segundo Ctrl+C.
    with uninterrupted():
        try:
            keyboard.restore(original)
        except (OSError, RuntimeError) as failure:
            raise RuntimeError(f"O estado original NÃO foi confirmado: {failure} "
                               f"Cópia em {folder / f'antes-{stamp}.json'}.") from error
    person.say(f"\nTeclado devolvido e conferido. {keyboard.writes} escritas. "
               f"Respostas em {results_path}.")
    if error:
        raise error
    return results


@contextlib.contextmanager
def uninterrupted():
    names = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)
    previous = [signal.signal(name, signal.SIG_IGN) for name in names]
    try:
        yield
    finally:
        for name, handler in zip(names, previous):
            signal.signal(name, handler)


def interrupt(*_):
    raise KeyboardInterrupt


def run(modes, folder):
    for name in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(name, interrupt)
    # A mesma trava do auxiliar: com ela, o Alloy vê o teclado ocupado.
    with open("/run/alloy-hid/vata.state", "r+b") as state:
        try:
            fcntl.flock(state, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RuntimeError("O Alloy está usando o teclado. Feche o aplicativo.") from None
        fd = open_hid(locate_vata())
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)

            def transfer(packet):
                return exchange(fd, packet,
                                lambda data: len(data) == 64 and data[:7] == packet[:7])

            session(Keyboard(transfer), Person(), modes, folder)
        finally:
            os.close(fd)


def self_test():
    """Vetores de RESULTADOS.md/PROTOCOL.md e o roteiro num teclado falso."""
    import tempfile

    for arguments, prefix in (
        ((1,), "04 01 00 01 00 00 00 00"),
        ((2,), "04 02 00 02 00 00 00 00"),
        ((3, 0, 44), "04 2f 00 03 2c 00 00 00"),
        ((5, 42, 42), "04 59 00 05 2a 2a 00 00"),
        ((6, EFFECT, b"\x0c"), "04 13 00 06 01 00 00 00 0c"),
        ((6, BRIGHTNESS, b"\x00"), "04 08 00 06 01 01 00 00 00"),
        ((6, SPEED, b"\x04"), "04 0d 00 06 01 02 00 00 04"),
        ((6, DIRECTION, b"\xff"), "04 09 01 06 01 03 00 00 ff"),
        ((6, COLOR, BLUE), "04 0d 01 06 03 05 00 00 00 00 ff"),
    ):
        assert report(*arguments) == bytes.fromhex(prefix).ljust(64, b"\0"), prefix
    for arguments in ((4, 0, b"\0"), (8,), (10,), (17, 0, b"\0"), (6, 17, b"\x01"),
                      (6, 42, b"\x01"), (6, EFFECT, b"\1\2"), (5, 0, 56)):
        try:
            report(*arguments)
        except ValueError:
            continue
        raise AssertionError(arguments)

    class Fake:
        def __init__(self, fail_at=None, clobber=None):
            self.data = bytearray(126)
            self.data[:8] = bytes.fromhex("04 02 01 ff 00 12 34 56")
            self.open, self.count, self.fail_at, self.clobber = False, 0, fail_at, clobber

        def __call__(self, packet):
            reply = bytearray(packet)
            command, size = packet[3], packet[4]
            offset = int.from_bytes(packet[5:7], "little")
            if command == 5:
                reply[8:8 + size] = self.data[offset:offset + size]
            elif command == 6:
                assert self.open
                self.count += 1
                if self.count == self.fail_at:
                    raise TimeoutError("Sem resposta.")
                self.data[offset:offset + size] = packet[8:8 + size]
                if self.count == self.clobber:
                    self.data[20] ^= 1
            elif command in (1, 2):
                self.open = command == 1
            return bytes(reply)

    class Script(Person):
        def __init__(self, *keys):
            self.keys = list(keys)

        def say(self, text):
            pass

        def choose(self, text, options):
            key = self.keys.pop(0) if self.keys else ("1" if "1" in options else "\n")
            if key == "^C":
                raise KeyboardInterrupt
            assert key in options, (key, options)
            return key

    def play(modes, person, folder, **faults):
        fake = Fake(**faults)
        before = bytes(fake.data)
        keyboard = Keyboard(fake, sleep=lambda _: None)
        try:
            return session(keyboard, person, modes, Path(folder), wait=lambda _: None), fake, before
        except (OSError, RuntimeError) as failure:
            return failure, fake, before

    with tempfile.TemporaryDirectory() as folder:
        results, fake, before = play((12,), Script("2", "n", "s", "n"), folder)
        assert results["12"]["visto"] == {"mais_rapida": 5, "ok": False, "brilho": True,
                                          "direcao": False}
        assert results["12"]["escrito_e_relido"]["direcao"] == [0xFF, 0x00]
        assert bytes(fake.data) == before
        # Para no segundo efeito e depois continua dele.
        results, fake, before = play(CATALOG, Script("\n", "1", "q"), folder)
        assert set(results) == {"12", "1"} and bytes(fake.data) == before
        results, fake, before = play(CATALOG, Script(), folder)
        assert set(results) == {str(mode) for mode in EFFECTS} and bytes(fake.data) == before
        total = fake.count
    with tempfile.TemporaryDirectory() as folder:
        _, fake, before = play((12,), Script("1", "r", "^C"), folder)
        assert bytes(fake.data) == before
        for step in range(1, 17):
            failure, fake, before = play((12,), Script(), folder, fail_at=step)
            assert isinstance(failure, TimeoutError) and bytes(fake.data) == before, step
        # Falha já na devolução: não insiste, avisa e aponta a cópia.
        failure, fake, before = play((12,), Script(), folder, fail_at=18)
        assert "NÃO foi confirmado" in str(failure) and "antes-" in str(failure)
        # Um byte alheio mudou: para sem escrever mais nada e avisa.
        failure, fake, before = play((12,), Script(), folder, clobber=4)
        assert "NÃO foi confirmado" in str(failure) and fake.count == 4
        copies = list(Path(folder).glob("antes-*.json"))
        assert json.loads(copies[0].read_text())["registros"][0] == before[:42].hex()
    print(f"Conferido sem teclado: 9 vetores, recusas, falhas e {len(EFFECTS)} efeitos "
          f"({total} campos gravados no catálogo inteiro).")


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--executar", choices=("corrida", "catalogo"))
    parser.add_argument("--efeito", type=int, choices=sorted(EFFECTS), action="append",
                        help="só estes efeitos, no lugar da lista de --executar")
    parser.add_argument("--pasta", type=Path,
                        default=Path.home() / ".local/share/alloy-engine/ensaio-iluminacao")
    args = parser.parse_args()
    if not args.executar:
        return self_test()
    modes = args.efeito or ((12,) if args.executar == "corrida" else CATALOG)
    run(tuple(modes), args.pasta)


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
