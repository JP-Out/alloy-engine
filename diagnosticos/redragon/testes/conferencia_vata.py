"""Conferência curta no VATA PRO: paleta do Surmount, sentido e ritmo (REF-042).

Três partes independentes, da mais importante para a menos. Cada uma começa só
depois de um Enter e pode ser pulada; `q` para tudo. As perguntas não dizem o
resultado esperado. O estado original é guardado em disco antes da primeira
escrita e devolvido ao sair, inclusive com Ctrl+C, erro ou terminal fechado.

    paleta    até 5 escritas: quais cores o byte `+0x11` escolhe no Surmount
    sentido   4 escritas: para onde vão Lâmina Veloz e Vulto do Espectro
    ritmo     2 escritas: quanto dura uma volta de Respiração e de Corredor

Mais uma, no fim, para devolver o original. Sem argumentos, só confere os
relatórios e a lógica com um teclado falso. `--executar` escreve na memória do
teclado e exige autorização. Rode com o Alloy fechado:

    sudo -g alloy-hid python3 conferencia_vata.py --executar
    sudo -g alloy-hid python3 conferencia_vata.py --executar paleta ritmo

Se o ensaio foi cortado (energia, cabo ou processo morto), um novo é recusado e
este comando devolve o estado original pela cópia guardada:

    sudo -g alloy-hid python3 conferencia_vata.py --restaurar

A paleta é um byte do registro de iluminação do perfil 1, o mesmo que o
configurador oficial escreve. Nada aqui toca cor por tecla, teclas ou macros.
"""
import argparse
from pathlib import Path
import statistics
import sys
import termios
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from efeitos_vata import (
    BLUE, BRIGHTNESS, COLOR, DIRECTION, EFFECT, FLAG, RECORDS, SPEED, Keyboard, Person,
    Stop, frame, give_back, pending_copies, recover, report, restorable, run, save)

PALETTE, PALETTES = 0x11, range(4)
MAX_WRITES = 12
PARTS = ("paleta", "sentido", "ritmo")
TITLES = {
    "paleta": "Paleta do Surmount, uns 2 minutos, até 5 gravações",
    "sentido": "Sentido de Lâmina Veloz e Vulto do Espectro, 1 minuto, 4 gravações",
    "ritmo": "Ritmo de Respiração e Corredor, uns 2 minutos, 2 gravações",
}
START = "Enter = começar, já olhando para o teclado   p = pular esta parte   q = parar"
NEXT = "Enter = próxima, já olhando para o teclado   q = parar"
# Fora de ordem, para a resposta vir do teclado e não da sequência.
PALETTE_ORDER = (2, 0, 3, 1)
SEEN = {"1": "vermelho ou rosa", "2": "amarelo ou laranja", "3": "verde",
        "4": "azul ou azul-claro", "0": "outra"}
TYPING = {"1": "mais forte", "2": "mais clara", "0": "não mudou"}
WAYS = {
    3: ("Lâmina Veloz", "Para que lado as ondas foram?  1 = esquerda   2 = direita   "
                        "0 = não deu para ver", {"1": "esquerda", "2": "direita", "0": None}),
    18: ("Vulto do Espectro", "Para onde as cores foram?  1 = do meio para as pontas   "
                              "2 = das pontas para o meio   0 = não deu para ver",
         {"1": "espalha", "2": "converge", "0": None}),
}
# Volta estimada na velocidade mais lenta: passos × tiques por passo do firmware
# 0105 × 0,8875 ms, o tique que a volta cronometrada do Spectrum dá.
SLOW, TICK = 5, 0.8875e-3
LAPS = {
    5: ("Respiração", "o teclado inteiro chegar no MAIS CLARO", 8320 * TICK),
    1: ("Corredor", "a parte MAIS CLARA passar pela tecla Esc", 3648 * TICK),
}
TAPS = 5
# Enter repetido ou segurado não é outra volta. Fica bem abaixo da mais curta
# (3,24 s): ainda aceitaria um teclado três vezes mais rápido que a estimativa.
BOUNCE = 1.0


def palette_report(command, offset=0, data=b""):
    """O escopo do catálogo mais um byte de paleta, de 0 a 3."""
    if command == 6 and offset == PALETTE:
        if not isinstance(data, bytes) or len(data) != 1 or data[0] not in PALETTES:
            raise ValueError("Paleta fora do escopo do ensaio.")
        return frame(command, offset, data)
    return report(command, offset, data)


class PaletteKeyboard(Keyboard):
    report = staticmethod(palette_report)
    fields = (*Keyboard.fields, (PALETTE, 1))

    def write(self, *fields):
        if self.writes >= MAX_WRITES:
            raise RuntimeError("Limite de escritas do ensaio atingido.")
        return super().write(*fields)

    def restore(self, original):
        changed = self.read()[0][PALETTE] != original[0][PALETTE]
        if changed and original[0][PALETTE] not in PALETTES:
            raise RuntimeError("A paleta guardada na cópia está fora do esperado.")
        super().restore(original)


def one(value):
    return bytes((value,))


def palette(keyboard, person, wait, clock, note):
    keyboard.write((EFFECT, one(17)), (BRIGHTNESS, one(5)))
    for index, value in enumerate(PALETTE_ORDER, 1):
        person.say(f"\nPaleta {index} de {len(PALETTE_ORDER)}.")
        if person.choose(NEXT, "\nq") == "q":
            raise Stop
        if keyboard.read()[0][PALETTE] != value:
            keyboard.write((PALETTE, one(value)))
        wait(3)
        key = person.choose("Que cor ficou nas teclas?  1 = vermelho ou rosa   "
                            "2 = amarelo ou laranja   3 = verde   4 = azul ou azul-claro   "
                            "0 = outra", "12340")
        note(f"paleta {value}", SEEN[key])
    person.say("\nAgora digite rápido, qualquer letra, por uns 10 segundos.")
    wait(10)
    key = person.choose("Digitando, a cor ficou:  1 = mais forte   2 = mais clara   "
                        "0 = não mudou", "120")
    note("digitando", TYPING[key])


def direction(keyboard, person, wait, clock, note):
    for mode, (name, question, options) in WAYS.items():
        person.say(f"\n{name}.")
        for value in (0xFF, 0x00):
            if person.choose(NEXT, "\nq") == "q":
                raise Stop
            keyboard.write(*(() if value == 0 else (
                (EFFECT, one(mode)), (BRIGHTNESS, one(5)), (SPEED, one(SLOW)),
                (FLAG, one(0)), (COLOR, BLUE))), (DIRECTION, one(value)))
            wait(5)
            key = person.choose(question, "".join(options))
            note(f"{name} {value:02x}", options[key])


def rhythm(keyboard, person, wait, clock, note):
    for mode, (name, moment, estimate) in LAPS.items():
        person.say(f"\n{name}. Aperte Enter cada vez que {moment}, {TAPS} vezes.")
        if person.choose(NEXT, "\nq") == "q":
            raise Stop
        keyboard.write((EFFECT, one(mode)), (BRIGHTNESS, one(5)), (SPEED, one(SLOW)),
                       (FLAG, one(0)), (COLOR, BLUE), (DIRECTION, one(0xFF)))
        taps = []
        previous = None
        while len(taps) < TAPS:
            person.choose(f"  {len(taps) + 1} de {TAPS}: Enter", "\n")
            now = clock()
            # Conta do último toque, aceito ou não: a tecla segurada nunca vale.
            if previous is None or now - previous >= BOUNCE:
                taps.append(now)
            else:
                person.say("  Muito perto do anterior: não contou.")
            previous = now
        laps = [round(after - before, 2) for before, after in zip(taps, taps[1:])]
        note(name, {"voltas_s": laps, "mediana_s": statistics.median(laps),
                    "estimada_s": round(estimate, 2)})


STEPS = {"paleta": palette, "sentido": direction, "ritmo": rhythm}


def session(keyboard, person, parts, folder, wait=time.sleep, clock=time.monotonic):
    """Guarda o original, faz as partes aceitas e devolve o original no fim."""
    folder.mkdir(parents=True, exist_ok=True)
    if copies := pending_copies(folder):
        raise RuntimeError(f"Um ensaio anterior não devolveu o teclado: {copies[0]}. "
                           "Rode primeiro com --restaurar. Nada foi escrito.")
    original = keyboard.read()
    if not restorable(original):
        raise RuntimeError("O teclado está num estado que o ensaio não saberia devolver: "
                           f"{original[0][:8].hex(' ')}. Nada foi escrito.")
    stored = original[0][PALETTE]
    person.say(f"Registro lido: {original[0].hex(' ')}\nPaleta guardada agora: {stored}.")
    if "paleta" in parts and stored not in PALETTES:
        raise RuntimeError(f"O byte da paleta vale {stored}, fora de 0 a 3. O lugar dela pode "
                           "ser outro: a parte da paleta não pode ser feita. Nada foi escrito.")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    copy, results_path = folder / f"antes-{stamp}.json", folder / f"conferencia-{stamp}.json"
    backup = {"registros": [data.hex() for data in original], "devolvido": False}
    save(copy, backup)
    results = {"paleta_original": stored, "partes": {}}
    try:
        for index, part in enumerate(parts, 1):
            person.say(f"\n=== Parte {index} de {len(parts)}: {TITLES[part]} ===")
            key = person.choose(START, "\npq")
            if key == "q":
                raise Stop
            if key == "p":
                continue
            answers = results["partes"][part] = {}

            def note(name, answer):
                # A cada resposta: parar no meio não perde o que já foi visto.
                answers[name] = answer
                save(results_path, results)

            STEPS[part](keyboard, person, wait, clock, note)
    except (Stop, KeyboardInterrupt):
        pass
    finally:
        give_back(keyboard, original, copy, backup)
    person.say(f"\nTeclado devolvido e conferido. {keyboard.writes} escritas."
               + (f" Respostas em {results_path}." if results["partes"] else ""))
    return results


def self_test():
    """Escopo, contagem, falha em cada escrita e devolução num teclado falso."""
    import json
    import tempfile

    assert palette_report(6, PALETTE, b"\x02")[:9] == bytes.fromhex("04 1a 00 06 01 11 00 00 02")
    for arguments in ((6, PALETTE, b"\x04"), (6, PALETTE, b"\0\0"), (6, PALETTE, 1),
                      (6, PALETTE + 1, b"\0"), (6, PALETTE + 42, b"\0"), (6, 8, b"\0"),
                      (17, 0, b"\0"), (4, 0, b"\0")):
        try:
            palette_report(*arguments)
        except ValueError:
            continue
        raise AssertionError(arguments)

    class Fake:
        def __init__(self, stored=1, fail_at=None, clobber=None):
            self.data = bytearray(126)
            self.data[:8] = bytes.fromhex("06 05 00 00 00 5b 38 0a")
            self.data[PALETTE] = stored
            self.open, self.count, self.touched = False, 0, set()
            self.fail_at, self.clobber = fail_at, clobber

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
                self.touched.update(range(offset, offset + size))
                if self.count == self.clobber:
                    self.data[20] ^= 1
            else:
                assert command in (1, 2, 3)
                self.open = command == 1
            return bytes(reply)

    now = 0.0

    def advance(seconds):
        nonlocal now
        now += seconds

    class Script(Person):
        """Responde sempre a primeira opção, menos nas teclas marcadas."""

        def __init__(self, special=None):
            self.special, self.asked, self.said = special or {}, 0, []

        def say(self, text):
            self.said.append(text)

        def choose(self, text, options):
            self.asked += 1
            advance(7.4 if "de 5: Enter" in text else 1)
            key = self.special.get(self.asked, options[0])
            if isinstance(key, BaseException):
                raise key
            assert key in options, (key, options)
            return key

    def play(folder, parts=PARTS, person=None, **faults):
        fake, person = Fake(**faults), person or Script()
        before = bytes(fake.data)
        keyboard = PaletteKeyboard(fake, sleep=advance, clock=lambda: now)
        try:
            result = session(keyboard, person, parts, Path(folder), advance, lambda: now)
        except Exception as failure:
            result = failure
        return result, fake, before, keyboard, person

    counts = {}
    for parts in ((part,) for part in PARTS):
        for stored in PALETTES:
            with tempfile.TemporaryDirectory() as folder:
                result, fake, before, keyboard, _ = play(folder, parts, stored=stored)
                assert list(result["partes"]) == list(parts), result
                assert bytes(fake.data) == before and not pending_copies(Path(folder))
                assert fake.touched <= {*range(8), PALETTE}
                counts[parts[0]] = max(counts.get(parts[0], 0), keyboard.writes)
    # A devolução entra em cada contagem.
    assert counts == {"paleta": 6, "sentido": 5, "ritmo": 3}, counts
    with tempfile.TemporaryDirectory() as folder:
        began = now
        result, fake, before, keyboard, person = play(folder)
        assert keyboard.writes == 12 and bytes(fake.data) == before
        assert result["partes"]["ritmo"]["Respiração"]["mediana_s"] == 7.4
        assert result["partes"]["ritmo"]["Respiração"]["estimada_s"] == 7.38
        assert result["partes"]["ritmo"]["Corredor"]["estimada_s"] == 3.24
        minutes, questions, total = (now - began) / 60, person.asked, fake.count
    # Batida dupla e Enter segurado não contam como voltas, nas duas medidas.
    class Hasty(Script):
        gaps = ()

        def choose(self, text, options):
            if "de 5: Enter" in text:
                advance(self.gaps[self.asked % len(self.gaps)])
                self.asked += 1
                return "\n"
            return super().choose(text, options)

    for lap in (LAPS[5][2], LAPS[1][2]):
        for extra in ((0.1,), (0.1, 0.1), (0.03,) * 60):
            person = Hasty()
            person.gaps = (lap - sum(extra), *extra)
            with tempfile.TemporaryDirectory() as folder:
                result, fake, before, keyboard, _ = play(folder, ("ritmo",), person)
                for answer in result["partes"]["ritmo"].values():
                    assert abs(answer["mediana_s"] - lap) < 0.02, (lap, extra, answer)
                assert keyboard.writes == 3 and bytes(fake.data) == before
    # Parar na terceira paleta guarda as duas respostas já dadas.
    with tempfile.TemporaryDirectory() as folder:
        play(folder, person=Script({6: "q"}))
        kept, = Path(folder).glob("conferencia-*.json")
        assert list(json.loads(kept.read_text())["partes"]["paleta"]) == ["paleta 2", "paleta 0"]
    # Pular, parar ou interromper em qualquer pergunta sempre devolve o original.
    with tempfile.TemporaryDirectory() as folder:
        result, fake, before, keyboard, _ = play(folder, person=Script({1: "p", 2: "p", 3: "p"}))
        assert not result["partes"] and not fake.count and not keyboard.writes
    for at in range(1, questions + 1):
        for error in (KeyboardInterrupt(), OSError(5, "EIO"), EOFError("fechado")):
            with tempfile.TemporaryDirectory() as folder:
                result, fake, before, *_ = play(folder, person=Script({at: error}))
                assert bytes(fake.data) == before and not pending_copies(Path(folder)), at
    # Cada campo gravado falha uma vez, na ida ou na devolução.
    recovered = 0
    for step in range(1, total + 1):
        with tempfile.TemporaryDirectory() as folder:
            result, fake, before, keyboard, _ = play(folder, fail_at=step)
            if pending_copies(Path(folder)):
                assert "NÃO foi confirmado" in str(result) and "--restaurar" in str(result)
                recovered += 1
                fake.fail_at = None
                recover(keyboard, Script(), Path(folder))
            else:
                assert isinstance(result, TimeoutError)
            assert bytes(fake.data) == before and not pending_copies(Path(folder)), step
    assert recovered
    # Um byte alheio mudou: para, não escreve mais nada e avisa.
    with tempfile.TemporaryDirectory() as folder:
        result, fake, *_ = play(folder, clobber=3)
        assert "NÃO foi confirmado" in str(result) and fake.count == 3
    # Paleta guardada fora do esperado: só as outras partes são aceitas.
    for stored in (4, 0xFF):
        with tempfile.TemporaryDirectory() as folder:
            result, fake, before, *_ = play(folder, stored=stored)
            assert "Nada foi escrito" in str(result) and not fake.count
            assert not list(Path(folder).iterdir())
            result, fake, before, *_ = play(folder, ("sentido", "ritmo"), stored=stored)
            assert len(result["partes"]) == 2 and bytes(fake.data) == before
            assert PALETTE not in fake.touched
    # Cópia com paleta impossível: recusada antes de abrir a transação.
    with tempfile.TemporaryDirectory() as folder:
        fake = Fake(stored=2)
        before, bad = bytes(fake.data), bytearray(fake.data)
        bad[PALETTE] = 9
        save(Path(folder) / "antes-x.json", {
            "registros": [bad[at:at + 42].hex() for at in RECORDS], "devolvido": False})
        try:
            recover(PaletteKeyboard(fake), Script(), Path(folder))
        except RuntimeError as refusal:
            assert "fora do esperado" in str(refusal) and not fake.count
        else:
            raise AssertionError("Paleta impossível aceita.")
        assert bytes(fake.data) == before
        assert json.loads((Path(folder) / "antes-x.json").read_text())["devolvido"] is False
    print(f"Conferido sem teclado: escopo, recusas, interrupção em cada uma das {questions} "
          f"perguntas e falha em cada um dos {total} campos gravados. Escritas: até 5 na paleta, "
          f"4 no sentido, 2 no ritmo e 1 na devolução, em uns {minutes:.0f} min sem contar as respostas.")


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--executar", nargs="*", metavar="PARTE", choices=PARTS,
                        help=f"todas as partes, ou só as pedidas: {', '.join(PARTS)}")
    action.add_argument("--restaurar", action="store_true",
                        help="devolve o estado guardado por um ensaio cortado")
    parser.add_argument("--pasta", type=Path,
                        default=Path.home() / ".local/share/alloy-engine/ensaio-iluminacao")
    args = parser.parse_args()
    if args.restaurar:
        return run(lambda keyboard, person: recover(keyboard, person, args.pasta),
                   PaletteKeyboard)
    if args.executar is None:
        return self_test()
    parts = tuple(part for part in PARTS if part in (args.executar or PARTS))
    run(lambda keyboard, person: session(keyboard, person, parts, args.pasta), PaletteKeyboard)


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyError, EOFError, termios.error,
            KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
