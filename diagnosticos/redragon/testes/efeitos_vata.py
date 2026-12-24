"""Roteiro automático dos efeitos do VATA PRO (REF-037 e REF-041).

Percorre um efeito por vez e, em cada um, seleciona, varia brilho, velocidade,
direção e cor (só o que o configurador oficial oferece para ele), relê o teclado
depois de cada escrita e faz uma ou duas perguntas no fim. Cada efeito só começa
depois de um Enter. Usa só amostras de cada controle e respeita os limites de
frequência do auxiliar. O estado original é guardado em disco antes da primeira
escrita e devolvido ao sair, inclusive com Ctrl+C, erro ou terminal fechado.

Sem argumentos, só confere os relatórios e a lógica com um teclado falso.
`--executar` escreve no teclado e exige autorização: a seleção de efeito, e
possivelmente os demais campos, ficam na memória do aparelho. Rode com o Alloy
fechado e com o grupo que acessa a interface de controle:

    sudo -g alloy-hid python3 efeitos_vata.py --executar corrida
    sudo -g alloy-hid python3 efeitos_vata.py --executar catalogo

`catalogo` continua de onde parou. Se o ensaio foi cortado (energia, cabo ou
processo morto), a cópia guardada fica como não devolvida, um novo ensaio é
recusado e este comando devolve o estado original por ela:

    sudo -g alloy-hid python3 efeitos_vata.py --restaurar

Nada aqui toca paleta, teclas ou macros.
"""
import argparse
from collections import deque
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
from hid_probe import attr, open_hid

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
# Amostras: apagado, mínimo e máximo do brilho; extremos da velocidade.
BRIGHTNESSES, SPEEDS = (0, 1, 5), (0, 5)
RED, BLUE = b"\xff\x00\x00", b"\x00\x00\xff"
# Limites do auxiliar (store.rs): 500 ms entre escritas, 20 por minuto e 200
# por hora. O teto por execução fica abaixo do último.
GAP, PER_MINUTE, MAX_WRITES = 0.5, 20, 180
START = "Enter = começar, já olhando para o teclado   q = parar"
STATE = "/run/alloy-hid/vata.state"
SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT, signal.SIGTSTP)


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
    return frame(command, offset, data)


def frame(command, offset=0, data=b""):
    """Monta o relatório de 64 bytes. Quem chama confere antes se ele é permitido."""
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

    report = staticmethod(report)
    # Campos que o ensaio pode mudar e, por isso, devolve.
    fields = ((EFFECT, 1), (BRIGHTNESS, 1), (SPEED, 1), (DIRECTION, 1), (FLAG, 1), (COLOR, 3))

    def __init__(self, transfer, sleep=time.sleep, clock=time.monotonic):
        self.transfer, self.sleep, self.clock = transfer, sleep, clock
        self.writes, self.recent = 0, deque(maxlen=PER_MINUTE)

    def pace(self):
        """Espera o que faltar para respeitar os limites de frequência."""
        if self.recent:
            ready = self.recent[-1] + GAP
            if len(self.recent) == PER_MINUTE:
                ready = max(ready, self.recent[0] + 60)
            self.sleep(max(0, ready - self.clock()))

    def ask(self, *arguments):
        packet = self.report(*arguments)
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
        self.pace()
        return self.commit(*fields)

    def commit(self, *fields):
        before = self.read()
        record = bytearray(before[0])
        for offset, data in fields:
            record[offset:offset + len(data)] = data
        self.writes += 1
        self.recent.append(self.clock())
        # Um sinal espera o `02`: nenhuma interrupção deixa a transação aberta.
        previous = signal.pthread_sigmask(signal.SIG_BLOCK, SIGNALS)
        try:
            try:
                self.ask(1)
                for offset, data in fields:
                    self.ask(6, offset, data)
            finally:
                self.sleep(0.010)
                self.ask(2)
        finally:
            signal.pthread_sigmask(signal.SIG_SETMASK, previous)
        after = self.read()
        if after != (bytes(record), *before[1:]):
            raise RuntimeError(
                f"Releitura diferente do pedido: {after[0].hex(' ')} "
                f"em vez de {bytes(record).hex(' ')}.")
        return after

    def restore(self, original):
        """Devolve os campos do ensaio. Nunca escreve fora deles."""
        current = self.read()
        mine = {at for offset, size in self.fields for at in range(offset, offset + size)}
        if current[1:] != original[1:] or any(
                now != before for at, (now, before) in enumerate(zip(current[0], original[0]))
                if at not in mine):
            raise RuntimeError("Mudou algo fora dos campos do ensaio. Nada mais foi escrito.")
        fields = [(offset, original[0][offset:offset + size])
                  for offset, size in self.fields
                  if current[0][offset:offset + size] != original[0][offset:offset + size]]
        if fields:
            # Uma transação só, que não espera nem depende do teto de escritas.
            self.commit(*fields)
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
                data = os.read(fd, 1)
                if not data:
                    raise EOFError("O terminal foi fechado.")
                key = data.decode("ascii", "ignore").lower()
                if key in ("\r", "\n"):
                    key = "\n"
                if key and key in options:
                    return key
        finally:
            termios.tcsetattr(fd, termios.TCSADRAIN, previous)

    def discard(self):
        """Joga fora o que foi digitado, para não cair no shell ao sair."""
        with contextlib.suppress(Exception):
            termios.tcflush(sys.stdin.fileno(), termios.TCIFLUSH)


def tour(keyboard, person, mode, wait):
    """Uma volta completa num efeito. Devolve o que foi escrito e relido."""
    name, controls, directions = EFFECTS[mode]
    done = {"brilho": [], "velocidade": [], "direcao": [], "cor": []}
    person.say(f"\n=== {name} ===")
    if person.choose(START, "\nq") == "q":
        raise Stop
    person.say("Olhe o teclado. Pode apertar letras para ver se ele reage.")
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
    person.say("Brilho: apaga, acende fraco e fica forte.")
    for level in BRIGHTNESSES:
        keyboard.write((BRIGHTNESS, bytes((level,))))
        done["brilho"].append(level)
        wait(1.6)
    if "V" in controls:
        for value, label in zip(SPEEDS, "AB"):
            keyboard.write((SPEED, bytes((value,))))
            done["velocidade"].append(value)
            person.say(f"Velocidade {label}.")
            wait(5)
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
        answer["mais_rapida"] = {"1": SPEEDS[0], "2": SPEEDS[1], "0": None}[key]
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
    with open(temporary, "w") as file:
        file.write(json.dumps(data, indent=2, ensure_ascii=False))
        file.flush()
        os.fsync(file.fileno())
    os.replace(temporary, path)
    # A cópia precisa estar no disco antes da primeira escrita no teclado.
    folder = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(folder)
    finally:
        os.close(folder)


def pending_copies(folder):
    """Cópias que nenhuma devolução confirmada marcou, da mais antiga à mais nova."""
    return [path for path in sorted(folder.glob("antes-*.json"))
            if json.loads(path.read_text()).get("devolvido") is not True]


def restorable(original):
    """O estado cabe no que a devolução aceita escrever."""
    return ([len(data) for data in original] == [42] * len(RECORDS)
            and original[0][EFFECT] in {4, 6, *EFFECTS}
            and max(original[0][BRIGHTNESS], original[0][SPEED]) <= 25)


def load_copy(path):
    """Lê e confere uma cópia antes de usá-la para escrever."""
    backup = json.loads(path.read_text())
    if backup.get("devolvido") is True:
        raise RuntimeError(f"A cópia {path} já foi devolvida. Nada foi escrito.")
    original = tuple(bytes.fromhex(data) for data in backup["registros"])
    if not restorable(original):
        raise RuntimeError(f"Cópia inválida: {path}. Nada foi escrito.")
    return backup, original


def give_back(keyboard, original, copy, backup):
    """Devolve, relê e só então marca a cópia como devolvida."""
    with uninterrupted():
        try:
            keyboard.restore(original)
        except Exception as failure:
            raise RuntimeError(
                f"O estado original NÃO foi confirmado: {failure} Desconecte e reconecte "
                f"o cabo do teclado antes de abrir o Alloy e rode este roteiro com "
                f"--restaurar. Cópia em {copy}.") from failure
        with contextlib.suppress(OSError):
            save(copy, {**backup, "devolvido": True})


def recover(keyboard, person, folder):
    """Devolve o estado guardado por um ensaio que foi cortado."""
    copies = pending_copies(folder)
    if not copies:
        person.say(f"Nenhuma cópia por devolver em {folder}. Nada foi escrito.")
        return
    if len(copies) > 1:
        raise RuntimeError("Há mais de uma cópia por devolver. Deixe na pasta só a do estado "
                           "desejado: " + ", ".join(map(str, copies)))
    backup, original = load_copy(copies[0])
    give_back(keyboard, original, copies[0], backup)
    person.say(f"Teclado devolvido e conferido por {copies[0]}. {keyboard.writes} escritas.")


def session(keyboard, person, modes, folder, wait=time.sleep):
    """Guarda o original, percorre os efeitos e devolve o original no fim."""
    folder.mkdir(parents=True, exist_ok=True)
    if copies := pending_copies(folder):
        raise RuntimeError(f"Um ensaio anterior não devolveu o teclado: {copies[0]}. "
                           "Rode primeiro com --restaurar. Nada foi escrito.")
    original = keyboard.read()
    if not restorable(original):
        raise RuntimeError("O teclado está num estado que o ensaio não saberia devolver: "
                           f"{original[0][:8].hex(' ')}. Nada foi escrito.")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    copy = folder / f"antes-{stamp}.json"
    backup = {"registros": [data.hex() for data in original], "devolvido": False}
    save(copy, backup)
    results_path = folder / "efeitos.json"
    results = json.loads(results_path.read_text()) if results_path.exists() else {}
    pending = [mode for mode in modes if str(mode) not in results] or list(modes)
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
        pass
    finally:
        # Vale para qualquer saída. Daqui até o fim nenhum sinal interrompe, e
        # nada é escrito na tela antes de a devolução ser conferida.
        give_back(keyboard, original, copy, backup)
    person.say(f"\nTeclado devolvido e conferido. {keyboard.writes} escritas. "
               f"Respostas em {results_path}.")
    return results


@contextlib.contextmanager
def uninterrupted():
    previous = [signal.signal(name, signal.SIG_IGN) for name in SIGNALS]
    try:
        yield
    finally:
        for name, handler in zip(SIGNALS, previous):
            signal.signal(name, handler)


def interrupt(*_):
    """Só o primeiro sinal interrompe; os seguintes não alcançam a devolução."""
    for name in SIGNALS:
        signal.signal(name, signal.SIG_IGN)
    raise KeyboardInterrupt


def connection(raw):
    """Conexão USB no formato do auxiliar (`Unit::connection`, device.rs)."""
    device = (raw / "device").resolve(strict=True).parents[1]
    return f"b{int(attr(device, 'busnum'))}d{int(attr(device, 'devnum'))}:{device.name}"


def refuse_blocked(state, unit):
    """Recusa a conexão que o auxiliar bloqueou (`History::blocks`, store.rs)."""
    header, *lines = state.splitlines() or ["alloy-hid v1"]
    if header != "alloy-hid v1" or any(line[:2] not in ("r ", "w ", "q ") for line in lines):
        raise RuntimeError("Registro do auxiliar ilegível. Nada foi escrito.")
    if any(line[2:] == unit or line[2:].startswith(unit + ":")
           for line in lines if line.startswith("q ")):
        raise RuntimeError("O Alloy bloqueou esta conexão depois de uma escrita sem confirmação. "
                           "Desconecte e reconecte o cabo do teclado antes do ensaio.")


def run(operation, keyboard=Keyboard):
    """Trava o teclado, confere a conexão e roda `operation(teclado, pessoa)`."""
    for name in SIGNALS:
        signal.signal(name, interrupt)
    # A mesma trava do auxiliar: com ela, o Alloy vê o teclado ocupado.
    with open(STATE, "rb") as state:
        try:
            fcntl.flock(state, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RuntimeError("O Alloy está usando o teclado. Feche o aplicativo.") from None
        raw = locate_vata()
        refuse_blocked(state.read().decode("ascii"), connection(raw))
        fd, person = open_hid(raw), Person()
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)

            def transfer(packet):
                # Um sinal espera a resposta, para ela não sobrar na fila.
                previous = signal.pthread_sigmask(signal.SIG_BLOCK, SIGNALS)
                try:
                    return exchange(fd, packet,
                                    lambda data: len(data) == 64 and data[:7] == packet[:7])
                finally:
                    signal.pthread_sigmask(signal.SIG_SETMASK, previous)

            operation(keyboard(transfer), person)
        finally:
            person.discard()
            os.close(fd)


def self_test():
    """Vetores de RESULTADOS.md/PROTOCOL.md e o roteiro num teclado falso."""
    import mmap
    import pty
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
        def __init__(self, *keys, starts=None):
            # `starts`: quantos efeitos começam antes de um `q` no início.
            self.keys, self.starts = list(keys), starts

        def say(self, text):
            if self.keys and isinstance(self.keys[0], Exception):
                raise self.keys[0]

        def choose(self, text, options):
            if text == START:
                if self.starts is None:
                    return "\n"
                self.starts -= 1
                return "\n" if self.starts >= 0 else "q"
            key = self.keys.pop(0) if self.keys else ("1" if "1" in options else "\n")
            if key == "^C":
                raise KeyboardInterrupt
            assert key in options, (key, options)
            return key

    now = 0.0

    def advance(seconds):
        nonlocal now
        now += seconds

    def play(modes, person, folder, **faults):
        fake = Fake(**faults)
        before = bytes(fake.data)
        fake.keyboard = Keyboard(fake, sleep=advance, clock=lambda: now)
        starts = []
        commit = fake.keyboard.commit
        fake.keyboard.commit = lambda *fields: (starts.append(now), commit(*fields))[1]
        fake.starts = starts
        try:
            return session(fake.keyboard, person, modes, Path(folder), wait=advance), fake, before
        except Exception as failure:
            return failure, fake, before

    with tempfile.TemporaryDirectory() as folder:
        results, fake, before = play((12,), Script("2", "n", "s", "n"), folder)
        assert results["12"]["visto"] == {"mais_rapida": 5, "ok": False, "brilho": True,
                                          "direcao": False}
        assert results["12"]["escrito_e_relido"]["direcao"] == [0xFF, 0x00]
        assert bytes(fake.data) == before
        race = fake.keyboard.writes
        # Para no segundo efeito e depois continua dele.
        results, fake, before = play(CATALOG, Script("\n", "1", "q"), folder)
        assert set(results) == {"12", "1"} and bytes(fake.data) == before
        results, fake, before = play(CATALOG, Script(), folder)
        assert set(results) == {str(mode) for mode in EFFECTS} and bytes(fake.data) == before
    with tempfile.TemporaryDirectory() as folder:
        began = now
        results, fake, before = play(CATALOG, Script(), folder)
        assert len(results) == len(CATALOG) and bytes(fake.data) == before
        total, minutes = fake.keyboard.writes, (now - began) / 60
        # A última é a devolução, que não espera.
        paced = fake.starts[:-1]
        assert all(b - a >= GAP - 1e-6 for a, b in zip(paced, paced[1:]))
        assert all(b - a >= 60 - 1e-6 for a, b in zip(paced, paced[PER_MINUTE:]))
        # Mesmo sem nenhuma pausa para olhar, o limite por minuto segura.
        keyboard = Keyboard(Fake(), sleep=advance, clock=lambda: now)
        began = now
        for index in range(PER_MINUTE + 1):
            keyboard.write((BRIGHTNESS, bytes((index % 6,))))
        assert now - began >= 60 - 1e-6
    # Parar antes de começar um efeito: nada dele é escrito, e o original volta.
    with tempfile.TemporaryDirectory() as folder:
        results, fake, before = play(CATALOG, Script(starts=0), folder)
        assert not results and not fake.count and not pending_copies(Path(folder))
        results, fake, before = play(CATALOG, Script(starts=1), folder)
        assert len(results) == 1 and fake.count and bytes(fake.data) == before
    with tempfile.TemporaryDirectory() as folder:
        _, fake, before = play((12,), Script("1", "r", "^C"), folder)
        assert bytes(fake.data) == before
        # Cada campo gravado na ida falha uma vez; o último é o da devolução.
        _, fake, _ = play((12,), Script(), folder)
        fields = fake.count
        out = fields - 4  # Efeito, brilho, velocidade e direção na devolução.
        for step in range(1, out + 1):
            failure, fake, before = play((12,), Script(), folder, fail_at=step)
            assert not pending_copies(Path(folder))
            assert isinstance(failure, TimeoutError) and bytes(fake.data) == before, step
        # Falha já na devolução: não insiste, avisa e aponta a cópia.
        failure, fake, before = play((12,), Script(), folder, fail_at=out + 1)
        assert "NÃO foi confirmado" in str(failure) and "antes-" in str(failure)
        assert "reconecte" in str(failure)
        # A cópia segue por devolver: outro ensaio é recusado e o comando recupera.
        copy, = pending_copies(Path(folder))
        fake.fail_at, changed = None, bytes(fake.data)
        assert changed != before
        try:
            session(fake.keyboard, Script(), (12,), Path(folder), wait=advance)
        except RuntimeError as refusal:
            assert "--restaurar" in str(refusal) and bytes(fake.data) == changed
        else:
            raise AssertionError("Ensaio aceito com cópia por devolver.")
        recover(fake.keyboard, Script(), Path(folder))
        assert bytes(fake.data) == before and not pending_copies(Path(folder))
        writes = fake.keyboard.writes
        recover(fake.keyboard, Script(), Path(folder))
        assert fake.keyboard.writes == writes
        # Cópia já devolvida, alterada ou mudança alheia: nada é escrito.
        for damage in ({"devolvido": True}, {"registros": [before[:41].hex()] * 3},
                       {"registros": [bytes(42).hex()] * 3},
                       {"registros": ["04" * 42] * 3}):
            good = {"registros": [before[at:at + 42].hex() for at in RECORDS], "devolvido": False}
            save(copy, {**good, **damage})
            try:
                give_back(fake.keyboard, load_copy(copy)[1], copy, good)
            except RuntimeError:
                assert fake.keyboard.writes == writes and bytes(fake.data) == before
                continue
            raise AssertionError(damage)
        copy.unlink()
        # A tela falhar não impede a devolução, qualquer que seja a exceção.
        for broken in (OSError(5, "EIO"), termios.error(5, "EIO"),
                       UnicodeEncodeError("ascii", "é", 0, 1, "x"), ValueError("fechado")):
            with tempfile.TemporaryDirectory() as clean:
                failure, fake, before = play((12, 1), Script("1", "\n", broken), clean)
            assert failure is broken and fake.count and bytes(fake.data) == before
        # Um byte alheio mudou: para sem escrever mais nada e avisa.
        failure, fake, before = play((12,), Script(), folder, clobber=4)
        assert "NÃO foi confirmado" in str(failure) and fake.count == 4
        copies = list(Path(folder).glob("antes-*.json"))
        assert json.loads(copies[0].read_text())["registros"][0] == before[:42].hex()

    # Interrompido em qualquer relatório da primeira escrita, por sinal ou por
    # erro: a transação é encerrada e o original volta.
    for command in (1, 6, 2):
        for cause in ("sinal", "erro"):
            with tempfile.TemporaryDirectory() as folder:
                fake, sent = Fake(), []
                before = bytes(fake.data)

                def transfer(packet):
                    sent.append(packet[3])
                    reply = fake(packet)
                    if packet[3] == command and sent.count(command) == 1:
                        if cause == "erro":
                            raise KeyboardInterrupt
                        os.kill(os.getpid(), signal.SIGINT)
                    return reply

                handler = signal.signal(signal.SIGINT, signal.default_int_handler)
                try:
                    session(Keyboard(transfer, sleep=advance, clock=lambda: now), Script(),
                            (12,), Path(folder), wait=advance)
                finally:
                    signal.signal(signal.SIGINT, handler)
                assert not fake.open and bytes(fake.data) == before, (command, cause)
                assert sent.count(1) == sent.count(2) <= 2
                assert not pending_copies(Path(folder))

    # Um original que a recuperação recusaria também impede o ensaio.
    for offset, value in ((EFFECT, 0), (EFFECT, 19), (EFFECT, 21), (EFFECT, 23),
                          (BRIGHTNESS, 26), (SPEED, 30)):
        with tempfile.TemporaryDirectory() as folder:
            fake = Fake()
            fake.data[offset] = value
            try:
                session(Keyboard(fake), Script(), (12,), Path(folder))
            except RuntimeError as refusal:
                assert "não saberia devolver" in str(refusal)
                assert not fake.count and not list(Path(folder).iterdir())
                continue
            raise AssertionError((offset, value))

    # Processo morto à força no meio: a cópia já está no disco e basta.
    with tempfile.TemporaryDirectory() as folder:
        shared, before = mmap.mmap(-1, 126), bytes(Fake().data)
        shared[:] = before
        child = os.fork()
        if not child:
            try:
                fake, person = Fake(), Script()
                fake.data = shared
                person.choose = lambda text, _: "\n" if text == START else os.kill(
                    os.getpid(), signal.SIGKILL)
                session(Keyboard(fake, sleep=lambda _: None), person, (12,), Path(folder),
                        wait=lambda _: None)
            finally:
                os._exit(1)
        assert os.waitpid(child, 0)[1] == signal.SIGKILL and bytes(shared) != before
        fake = Fake()
        fake.data = shared
        recover(Keyboard(fake, sleep=lambda _: None), Script(), Path(folder))
        assert bytes(shared) == before and not pending_copies(Path(folder))

    def closed_terminal(action, hangup):
        """Um pty de verdade: `action` age no terminal com a pergunta aberta."""
        reader, writer = os.pipe()
        child, master = pty.fork()
        if not child:
            verdict = b"erro"
            try:
                os.close(reader)
                for name in SIGNALS:
                    signal.signal(name, interrupt)
                if not hangup:
                    signal.signal(signal.SIGHUP, signal.SIG_IGN)
                fake, person = Fake(), Person()
                before = bytes(fake.data)
                with tempfile.TemporaryDirectory() as folder, contextlib.suppress(BaseException):
                    session(Keyboard(fake, sleep=lambda _: None), person, (12,), Path(folder),
                            wait=lambda _: None)
                person.discard()
                left = False
                with contextlib.suppress(Exception):
                    tty.setcbreak(0, termios.TCSANOW)
                    left = bool(select.select([0], [], [], 0)[0])
                    if left and not os.read(0, 1):
                        left = False
                if fake.count and bytes(fake.data) == before and not left:
                    verdict = b"devolvido"
            finally:
                os.write(writer, verdict)
                os._exit(0)
        os.close(writer)
        for question in (START, "Qual velocidade"):
            seen = b""
            while question.encode() not in seen or not seen.endswith(b"\n"):
                assert select.select([master], [], [], 10)[0], seen
                seen += os.read(master, 4096)
            time.sleep(0.2)
            if question == START:
                os.write(master, b"\n")
        master = action(master)
        assert select.select([reader], [], [], 10)[0], "A devolução não terminou."
        verdict = os.read(reader, 16)
        os.close(reader)
        if master is not None:
            os.close(master)
        os.waitpid(child, 0)
        assert verdict == b"devolvido", (action.__name__, hangup, verdict)

    def close(master):
        os.close(master)

    def twice(master):
        os.write(master, b"\x03\x03")
        return master

    def leftovers(master):
        os.write(master, b"\x03rm x\n")
        return master

    closed_terminal(close, hangup=True)
    closed_terminal(close, hangup=False)
    closed_terminal(twice, hangup=True)
    closed_terminal(leftovers, hangup=True)

    # Bloqueio do auxiliar: mesma conexão, também no formato antigo com o nó.
    for state in ("", "alloy-hid v1\nr 5\nw 9\n", "alloy-hid v1\nq b3d6:3-4\n",
                  "alloy-hid v1\nq b3d5:3-41\n"):
        refuse_blocked(state, "b3d5:3-4")
    for state, reason in (("alloy-hid v1\nw 9\nq b3d5:3-4\n", "bloqueou"),
                          ("alloy-hid v1\nq b3d5:3-4:240:7\n", "bloqueou"),
                          ("alloy-hid v2\n", "ilegível"), ("alloy-hid v1\nx\n", "ilegível")):
        try:
            refuse_blocked(state, "b3d5:3-4")
        except RuntimeError as refusal:
            assert reason in str(refusal), state
            continue
        raise AssertionError(state)
    print(f"Conferido sem teclado: vetores, recusas, falhas, terminal fechado, processo morto e {len(EFFECTS)} "
          f"efeitos. Escritas, com a devolução: {race} na corrida e {total} no catálogo, "
          f"que leva {minutes:.0f} min sem contar as respostas.")


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--executar", choices=("corrida", "catalogo"))
    action.add_argument("--restaurar", action="store_true",
                        help="devolve o estado guardado por um ensaio cortado")
    parser.add_argument("--efeito", type=int, choices=sorted(EFFECTS), action="append",
                        help="só estes efeitos, no lugar da lista de --executar")
    parser.add_argument("--pasta", type=Path,
                        default=Path.home() / ".local/share/alloy-engine/ensaio-iluminacao")
    args = parser.parse_args()
    if args.restaurar:
        return run(lambda keyboard, person: recover(keyboard, person, args.pasta))
    if not args.executar:
        return self_test()
    modes = args.efeito or ((12,) if args.executar == "corrida" else CATALOG)
    run(lambda keyboard, person: session(keyboard, person, tuple(modes), args.pasta))


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyError, EOFError, termios.error,
            KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
