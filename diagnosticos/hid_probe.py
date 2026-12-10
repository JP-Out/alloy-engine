"""Diagnóstico isolado do Alloy Engine. Consultas HID específicas e inventário Linux."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import select
import stat
import sys
import time

USB = Path("/sys/bus/usb/devices")
HIDRAW = Path("/sys/class/hidraw")
ASTRO = ("9886", "002c")
ASTRO_DESCRIPTOR = "6e8f1e3e59bdf99d6041ca2285d406ad52385a4cd31f100d2084fcb54052eefa"
VATA = ("0c45", "5004")
DEX = {("046d", "c0a0"), ("046d", "c547"), ("046d", "c54d")}


def attr(path, key):
    try:
        return (path / key).read_text().strip()
    except FileNotFoundError:
        return None


def usb_id(path):
    return attr(path, "idVendor"), attr(path, "idProduct")


def interfaces(device):
    return sorted(USB.glob(device.name + ":*"))


def hid_interfaces(interface):
    return [raw for raw in sorted(HIDRAW.glob("hidraw*"))
            if interface.resolve() in (raw / "device").resolve().parents]


def hid_reports(descriptor):
    """Lê metadados de coleções e tamanhos do descritor, nunca eventos de entrada."""
    global_state = dict(page=0, report=0, size=0, count=0)
    globals_stack, collections = [], []
    output, usage, i = {}, None, 0
    while i < len(descriptor):
        head = descriptor[i]
        i += 1
        if head == 0xFE:
            i += 2 + descriptor[i]
            continue
        width = (0, 1, 2, 4)[head & 3]
        chunk = descriptor[i:i + width]
        if len(chunk) != width:
            raise ValueError("Descritor HID truncado.")
        val = int.from_bytes(chunk, "little")
        i += width
        kind, tag = (head >> 2) & 3, head >> 4
        if kind == 1:
            keys = {0: "page", 7: "size", 8: "report", 9: "count"}
            if tag in keys:
                global_state[keys[tag]] = val
            elif tag == 10:
                globals_stack.append(global_state.copy())
            elif tag == 11:
                global_state = globals_stack.pop()
        elif kind == 2 and tag == 0 and usage is None:
            usage = val
        elif kind == 0:
            if tag == 10:
                collections.append((global_state["page"], usage))
            elif tag == 12:
                collections.pop()
            elif tag in (8, 9, 11) and collections:
                top_page, top_usage = collections[0]
                key = (top_page, top_usage, global_state["report"], {8: "IN", 9: "OUT", 11: "FEATURE"}[tag])
                output[key] = output.get(key, 0) + global_state["size"] * global_state["count"]
            usage = None
    return [{"usage_page": f"{page:04x}", "usage": use, "report_id": rid, "direction": direction,
             "bytes_with_id": (bits + 7) // 8 + bool(rid)}
            for (page, use, rid, direction), bits in output.items()]


def raw_info(raw):
    target = Path("/dev") / raw.name
    desc = (raw / "device/report_descriptor").read_bytes()
    try:
        mode = oct(stat.S_IMODE(target.stat().st_mode))
    except FileNotFoundError:
        mode = None
    return {"node": raw.name, "mode": mode,
            "rw_for_process": os.access(target, os.R_OK | os.W_OK),
            "descriptor_sha256": hashlib.sha256(desc).hexdigest(), "reports": hid_reports(desc)}


def snapshot():
    seen = []
    for device in sorted(USB.iterdir()):
        if usb_id(device) not in {ASTRO, VATA, *DEX}:
            continue
        functions = []
        for interface in interfaces(device):
            endpoints = [{key: attr(ep, key) for key in ("bEndpointAddress", "type", "wMaxPacketSize", "bInterval")}
                         for ep in sorted(interface.glob("ep_*"))]
            driver = interface / "driver"
            functions.append({
                "number": attr(interface, "bInterfaceNumber"), "class": attr(interface, "bInterfaceClass"),
                "subclass": attr(interface, "bInterfaceSubClass"), "protocol": attr(interface, "bInterfaceProtocol"),
                "driver": driver.resolve().name if driver.is_symlink() else None,
                "endpoints": endpoints, "hidraw": [raw_info(raw) for raw in hid_interfaces(interface)],
            })
        seen.append({"usb_id": ":".join(usb_id(device)), "port": device.name,
                     **{key: attr(device, key) for key in ("busnum", "devnum", "manufacturer", "product", "bcdDevice", "speed")},
                     "interfaces": functions})
    return seen


def locate(vid_pid, interface_number, usage_page, report):
    matches = []
    for device in USB.iterdir():
        if usb_id(device) != vid_pid:
            continue
        if vid_pid == VATA and attr(device, "bcdDevice") != "0105":
            continue
        for interface in interfaces(device):
            if attr(interface, "bInterfaceNumber") != interface_number:
                continue
            for raw in hid_interfaces(interface):
                rows = raw_info(raw)["reports"]
                directions = {row["direction"] for row in rows if row["usage_page"] == usage_page
                              and row["report_id"] == report and row["bytes_with_id"] == 64}
                if {"IN", "OUT"} <= directions:
                    matches.append(raw)
    if len(matches) != 1:
        raise RuntimeError(f"Esperava uma interface validada para {':'.join(vid_pid)}, encontrei {len(matches)}.")
    return matches[0]


def open_hid(raw):
    major, minor = (int(x) for x in attr(raw, "dev").split(":"))
    fd = os.open(Path("/dev") / raw.name, os.O_RDWR | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC)
    if os.fstat(fd).st_rdev != os.makedev(major, minor):
        os.close(fd)
        raise RuntimeError("O dispositivo mudou antes da consulta.")
    return fd


def exchange(fd, report, accepts, *, strict=False, timeout=1.2):
    # Descarta relatórios pendentes sem gravar seu conteúdo, inclusive eventos de teclas.
    for _ in range(24):
        if not select.select([fd], [], [], 0)[0]:
            break
        if strict:
            raise RuntimeError("Relatório pendente antes da consulta A50.")
        if not os.read(fd, 64):
            break
    if os.write(fd, report) != len(report):
        raise OSError("Envio HID incompleto.")
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if not select.select([fd], [], [], max(0, deadline - time.monotonic()))[0]:
            break
        reply = os.read(fd, 65 if strict else 64)
        if not reply:
            raise OSError("Interface HID desconectada.")
        if accepts(reply):
            return reply
        if strict:
            raise RuntimeError("Relatório inesperado na consulta A50.")
    raise TimeoutError(f"Sem resposta HID correspondente em {timeout:g} s.")


def a50_request(fd, code, params, *, strict=False, timeout=1.2):
    request = bytes([2, code, len(params), *params]).ljust(64, b"\0")
    reply = exchange(fd, request,
                     lambda data: (len(data) == 64 if strict else len(data) >= 3)
                     and data[0] == 2, strict=strict, timeout=timeout)
    status, length = reply[1:3]
    if length > len(reply) - 3:
        raise RuntimeError("Comprimento de resposta A50 inválido.")
    body = reply[3:3 + length]
    if status == 1:
        reason = body[4:].split(b"\0", 1)[0].decode("ascii", errors="replace")
        raise RuntimeError(reason or "A base recusou a consulta.")
    if status not in (0, 2) or not body:
        raise RuntimeError(f"Resposta A50 sem dados (status {status}).")
    return body


def a50_query(fd, code, params=(), *, strict=False):
    # Lista fechada de operações de leitura, conforme eh-fifty e astro-a50-linux.
    if code not in {0x03, 0x54, 0x55, 0x68, 0x69, 0x6A, 0x6C, 0x6E, 0x70, 0x72,
                    0x77, 0x7A, 0x7B, 0x7C, 0x83, 0xD6, 0xDA}:
        raise ValueError("Comando HID fora da lista de consultas.")
    return a50_request(fd, code, params, strict=strict)

def require_length(value, count):
    if len(value) < count:
        raise RuntimeError("Resposta incompleta.")
    return value


def echo(value, *prefix):
    if not value.startswith(bytes(prefix)):
        raise RuntimeError("A resposta não corresponde à consulta.")
    return value[len(prefix):]


def u16(data, offset):
    return int.from_bytes(require_length(data, offset + 2)[offset:offset + 2], "little")


def a50_native_reads(query, *, strict=False):
    def slider(index):
        return list(require_length(echo(query(0x68, [index]), 0x68, index), 2)[:2])

    def selected_banks(code):
        values = []
        for bank in (0, 1):
            body = query(code, [bank])
            if strict and len(body) != 1:
                raise RuntimeError(f"Banco nativo 0x{code:02x} sem valor inequívoco.")
            values.append(body[0])
        return values

    fields = ("stream_mic", "stream_chat", "stream_game", "stream_aux", "mic", "sidetone")
    for index, name in enumerate(fields):
        yield name, lambda index=index: slider(index)
    yield "noise_gate", lambda: list(require_length(echo(query(0x6A), 0x6A), 2)[:2])
    for name, code in (("balance_default", 0x77), ("alert_volume", 0x7A), ("mic_eq", 0x7B)):
        yield name, lambda code=code: selected_banks(code)


def a50_native_backup(raw):
    """Captura apenas os pares nativos do preflight, na mesma instância USB."""
    if os.geteuid() == 0:
        raise RuntimeError("Execute a sonda como usuário comum.")
    hid = (raw / "device").resolve(strict=True)
    interface, device = hid.parent, hid.parent.parent
    node = Path("/dev") / raw.name

    def stamp(path):
        item = path.stat(follow_symlinks=False)
        return item.st_dev, item.st_ino, item.st_rdev, item.st_ctime_ns

    def identity():
        if (raw / "device").resolve(strict=True) != hid:
            raise RuntimeError("A interface HID mudou.")
        return (stamp(device), stamp(interface), stamp(hid), stamp(node),
                attr(device, "busnum"), attr(device, "devnum"))

    descriptor = hashlib.sha256((hid / "report_descriptor").read_bytes()).hexdigest()
    if (usb_id(device) != ASTRO or attr(device, "bcdDevice") != "0000"
            or attr(interface, "bInterfaceNumber") != "06" or descriptor != ASTRO_DESCRIPTOR):
        raise RuntimeError("Identidade ou descritor A50 divergente.")
    witness = identity()
    fd = open_hid(raw)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        commands = 0

        def verify():
            item = os.fstat(fd)
            if (identity() != witness
                    or (item.st_dev, item.st_ino, item.st_rdev, item.st_ctime_ns) != witness[3]
                    or not os.access(node, os.R_OK | os.W_OK)):
                raise RuntimeError("A identidade ou a permissão HID mudou.")

        def query(code, params=()):
            nonlocal commands
            if code not in {0x03, 0x54, 0x55, 0x68, 0x6A, 0x77, 0x7A, 0x7B, 0xD6, 0xDA}:
                raise RuntimeError("Consulta fora do escopo dos bancos nativos.")
            verify()
            reply = a50_query(fd, code, params, strict=True)
            commands += 1
            verify()
            return reply

        def one_byte(value):
            if len(value) != 1:
                raise RuntimeError("Resposta A50 sem um valor inequívoco.")
            return value[0]

        def status():
            state = one_byte(query(0x54)) & 3
            if state == 0:
                raise RuntimeError("Headset desligado e fora da base.")
            return state

        def capture():
            headset = status()
            fields = {name: read() for name, read in a50_native_reads(query, strict=True)}
            if status() != headset:
                raise RuntimeError("O estado do fone mudou durante as leituras.")
            if any(any(value > 100 for value in pair) for name, pair in fields.items()
                   if name not in {"noise_gate", "mic_eq", "balance_default"}):
                raise RuntimeError("Percentual nativo fora do domínio.")
            if max(fields["noise_gate"]) > 3 or max(fields["mic_eq"]) > 2:
                raise RuntimeError("Modo nativo fora do domínio.")
            return headset, fields

        status()
        base = f"{int.from_bytes(require_length(query(0x03), 25)[21:25], 'little')}.{one_byte(query(0x55))}"
        headset = f"{int.from_bytes(require_length(query(0xDA, [10]), 4)[:4], 'little')}.{one_byte(query(0xD6, [10]))}"
        samples = [capture(), capture()]
        if samples[0][0] != samples[1][0]:
            raise RuntimeError("O estado do fone mudou entre as leituras.")
        dirty = sorted({name for _, sample in samples for name, pair in sample.items()
                        if pair[0] != pair[1]})
        unstable = [name for name in samples[0][1] if samples[0][1][name] != samples[1][1][name]]

        def preflight(sample):
            pair = lambda values: dict(zip(("active", "saved"), values))
            return {
                "sliders": [pair(sample[name]) for name in
                            ("stream_mic", "stream_chat", "stream_game", "stream_aux", "mic")],
                "sidetone": pair(sample["sidetone"]),
                "alerts": pair(sample["alert_volume"]),
                "noise_gate": pair(["streaming", "night", "home", "tournament"][value]
                                   for value in sample["noise_gate"]),
                "mic_eq": sample["mic_eq"],
                "default_balance": sample["balance_default"],
            }

        return {
            "version": 1,
            "usb": {"port": device.name, "busnum": witness[4], "devnum": witness[5],
                    "interface": "06", "hidraw": raw.name, "descriptor_sha256": descriptor},
            "firmware": {"base": base, "headset": headset},
            "headset_status": samples[0][0],
            "banks": [sample for _, sample in samples],
            "known_native_banks": [preflight(sample) for _, sample in samples],
            "dirty": dirty, "unstable": unstable, "get_count": commands,
        }
    finally:
        os.close(fd)



def a50_snapshot(fd):
    result, errors = {}, {}

    def run(key, read):
        try:
            result[key] = read()
        except (ValueError, RuntimeError, TimeoutError, OSError, IndexError) as exc:
            errors[key] = str(exc)

    def read_base():
        info = require_length(a50_query(fd, 0x03), 25)
        minor = a50_query(fd, 0x55)[0]
        return {"firmware": f"{int.from_bytes(info[21:25], 'little')}.{minor}",
                "internal_id": f"{u16(info, 4):04x}:{u16(info, 6):04x}"}

    def read_headset_firmware():
        major = int.from_bytes(require_length(a50_query(fd, 0xDA, [10]), 4)[:4], "little")
        return f"{major}.{a50_query(fd, 0xD6, [10])[0]}"

    def read_headset_id():
        info = require_length(a50_query(fd, 0x83, [1]), 8)
        return f"{u16(info, 4):04x}:{u16(info, 6):04x}"

    run("base", read_base)
    for key, code in (("headset_status", 0x54), ("battery", 0x7C)):
        run(key, lambda code=code: a50_query(fd, code)[0])
    if "headset_status" in result:
        state = result["headset_status"]
        result["headset_status"] = {"on": bool(state & 2), "docked": bool(state & 1)}
    if "battery" in result:
        battery = result["battery"]
        percent = battery & 0x7F
        result["battery"] = {"percent": percent if percent <= 100 else None, "charging": bool(battery & 0x80)}

    if result.get("headset_status", {}).get("on") is False and not result.get("headset_status", {}).get("docked"):
        return {**result, "notes": "Headset desligado e fora da base, demais consultas não enviadas.", "errors": errors}

    run("headset_firmware", read_headset_firmware)
    run("headset_internal_id", read_headset_id)
    run("eq_slot", lambda: a50_query(fd, 0x6C)[0])
    slot = result.get("eq_slot")
    if slot in (1, 2, 3):
        for saved in (0, 1):
            run(f"eq_name_{'saved' if saved else 'current'}",
                lambda saved=saved: echo(a50_query(fd, 0x6E, [slot, saved]), 0x6E, slot)
                .split(b"\0", 1)[0].decode("ascii", errors="replace"))
        run("eq_gains", lambda: [b - 12 for b in require_length(echo(a50_query(fd, 0x69, [slot]), 0x69, slot), 10)[:10]])
        def read_band(band):
            data = echo(a50_query(fd, 0x70, [slot, band]), 0x70, slot, band)
            return {"frequency_hz": u16(data, 4), "saved_frequency_hz": u16(data, 6),
                    "bandwidth_q12": u16(data, 0), "saved_bandwidth_q12": u16(data, 2)}
        for band in range(1, 6):
            run(f"eq_band_{band}", lambda band=band: read_band(band))

    run("balance_live", lambda: a50_query(fd, 0x72)[0])
    for key, read in a50_native_reads(lambda code, params=(): a50_query(fd, code, params)):
        run(key, read)
    return {**result, "errors": errors}


def a50_trial(fd):
    """Reduz em um ponto o volume de alertas ativo e verifica a restauração."""
    baseline = a50_snapshot(fd)
    print(json.dumps({"before": baseline}, ensure_ascii=False), flush=True)
    before = baseline.get("alert_volume")
    if not baseline.get("headset_status", {}).get("on") or not before or not 1 <= before[0] <= 100:
        raise RuntimeError("Headset ativo e volume de alertas acima de zero são necessários.")
    if before[0] != before[1]:
        raise RuntimeError("Já há alterações de alertas ativas sem salvar. Ajuste preservado.")

    def read_pair():
        return [a50_query(fd, 0x7A, [mode])[0] for mode in (0, 1)]

    def set_active(value):
        if not 0 <= value <= 100:
            raise ValueError("Volume fora da faixa.")
        echo(a50_request(fd, 0x76, [value]), 0x76)

    changed = before[0] - 1
    try:
        set_active(changed)
        trial = read_pair()
        print(json.dumps({"alert_volume_trial": trial}), flush=True)
        if trial != [changed, before[1]]:
            raise RuntimeError("O ajuste ou o valor salvo divergiu da leitura esperada.")
    finally:
        set_active(before[0])
        restored = read_pair()
        print(json.dumps({"alert_volume_restored": restored}), flush=True)
        if restored != before:
            raise RuntimeError("Falha ao confirmar a restauração do volume de alertas.")
    return {"confirmed": True}


def watch_keyboard(seconds):
    previous = object()
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            raw = locate(VATA, "01", "ff1c", 4)
            current = close_after(raw, keyboard_header)
            current["devnum"] = next(attr(port, "devnum") for port in USB.iterdir() if usb_id(port) == VATA)
        except (OSError, RuntimeError, ValueError, StopIteration) as exc:
            current = {"status": str(exc)}
        if current != previous:
            print(json.dumps(current, ensure_ascii=False), flush=True)
            previous = current
        time.sleep(0.8)


def keyboard_header(fd):
    # Leitura de oito bytes do cabeçalho de efeitos, comando EVision 0x05.
    # O descritor local confirma interface 01, ff1c, ID 04 e 64 bytes de IN/OUT.
    message = bytearray([4, 0, 0, 5, 8, 0, 0, 0] + [0] * 56)
    message[1:3] = sum(message[3:]).to_bytes(2, "little")
    reply = exchange(fd, message, lambda data: len(data) >= 16 and data[0] == 4
                     and data[1:7] == message[1:7])
    if reply[7]:
        raise RuntimeError(f"Leitura do cabeçalho rejeitada, status {reply[7]}.")
    mode, brightness, speed, direction, random, red, green, blue = reply[8:16]
    return {"mode_raw": mode, "brightness_raw": brightness, "speed_raw": speed,
            "direction_raw": direction, "random_raw": random,
            "rgb_raw": f"#{red:02X}{green:02X}{blue:02X}"}


def close_after(raw, operation):
    fd = open_hid(raw)
    try:
        return {"node": raw.name, **operation(fd)}
    finally:
        os.close(fd)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=("inventory", "status", "astro-native-backup",
                                          "astro-trial", "watch-keyboard"))
    parser.add_argument("--seconds", type=int, default=45)
    args = parser.parse_args()
    if not 1 <= args.seconds <= 60:
        parser.error("--seconds deve estar entre 1 e 60.")
    if args.scope == "watch-keyboard":
        watch_keyboard(args.seconds)
        return 0
    if args.scope == "inventory":
        print(json.dumps(snapshot(), ensure_ascii=False, indent=2))
        return 0
    if args.scope == "astro-native-backup":
        try:
            backup = a50_native_backup(locate(ASTRO, "06", "ff32", 2))
            print(json.dumps(backup, ensure_ascii=False, indent=2))
            return int(bool(backup["unstable"]))
        except (RuntimeError, OSError, ValueError) as exc:
            print(str(exc), file=sys.stderr)
            return 1
    if args.scope == "astro-trial":
        try:
            raw = locate(ASTRO, "06", "ff32", 2)
            print(json.dumps(close_after(raw, a50_trial), ensure_ascii=False))
            return 0
        except (RuntimeError, OSError, ValueError) as exc:
            print(str(exc), file=sys.stderr)
            return 1
    diagnostics = (
        ("astro_a50", ASTRO, "06", "ff32", 2, a50_snapshot),
        ("vata_pro", VATA, "01", "ff1c", 4, keyboard_header),
    )
    reports = {}
    failed = False
    for title, ids, interface, usage, report, operation in diagnostics:
        try:
            reports[title] = close_after(locate(ids, interface, usage, report), operation)
        except (OSError, ValueError, RuntimeError) as exc:
            reports[title] = {"error": str(exc)}
            failed = True
    print(json.dumps(reports, ensure_ascii=False, indent=2))
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
