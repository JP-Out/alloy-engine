"""Inspeção PipeWire-Pulse do Astro A50 e teste reversível de volume da saída Chat."""
import argparse
import json
import subprocess
import sys

ASTRO = {"device.vendor.id": "0x9886", "device.product.id": "0x002c"}
PACTLCMD = "/usr/bin/pactl"


def pactl(*args):
    return subprocess.run([PACTLCMD, *args], check=True, capture_output=True, text=True, timeout=5).stdout


def listing(group):
    return json.loads(pactl("--format=json", "list", group))


def astro(item):
    return all(item.get("properties", {}).get(field) == value for field, value in ASTRO.items())


def nodes(group):
    return [item for item in listing(group) if astro(item)]


def volume(node):
    channels = node["channel_map"]
    if isinstance(channels, str):
        channels = [name.strip() for name in channels.split(",")]
    return [node["volume"][channel]["value"] for channel in channels]


def summary():
    result = {"cards": [{"name": item["name"], "profile": item["active_profile"]}
                        for item in nodes("cards")]}
    for group in ("sinks", "sources"):
        result[group] = [
            {"name": node["name"], "id": node["index"], "state": node["state"],
             "format": node["sample_specification"], "muted": node["mute"], "volume_raw": volume(node)}
            for node in nodes(group) if not node["name"].endswith(".monitor")
        ]
    return result


def test_volume():
    matches = [node for node in nodes("sinks") if node["name"].endswith(".stereo-chat")]
    if len(matches) != 1:
        raise RuntimeError("Saída Chat exata do A50 indisponível.")
    original = matches[0]
    ident = original["properties"]["object.serial"]
    active = [stream for stream in listing("sink-inputs") if stream["sink"] == original["index"]]
    if active or original["state"] == "RUNNING":
        raise RuntimeError("Saída Chat em uso. Teste interrompido antes de alterar valores.")
    start = volume(original)
    lower = [max(0, value - 655) for value in start]
    if lower == start:
        raise RuntimeError("Saída Chat com volume zero. Teste pulado.")

    def same_sink():
        for node in nodes("sinks"):
            if node["name"] == original["name"] and node["properties"].get("object.serial") == ident:
                return node
        raise RuntimeError("A saída Chat foi removida ou recriada. Restauração automática indisponível.")

    def write(values):
        current = same_sink()
        if current["channel_map"] != original["channel_map"]:
            raise RuntimeError("Mapa de canais do A50 mudou durante o teste.")
        pactl("set-sink-volume", current["name"], *(str(value) for value in values))

    print(json.dumps({"chat_volume_original": start}), flush=True)
    try:
        write(lower)
        changed = volume(same_sink())
        print(json.dumps({"chat_volume_apos_ajuste": changed}), flush=True)
        if changed != lower:
            raise RuntimeError("O valor lido não coincide com o ajuste solicitado.")
    finally:
        write(start)
        restored = same_sink()
        print(json.dumps({"chat_volume_restaurado": volume(restored), "mute_restaurado": restored["mute"]}), flush=True)
        if volume(restored) != start or restored["mute"] != original["mute"]:
            raise RuntimeError("O estado final não coincide com o original.")
    return {"ajuste_e_reversao_confirmados": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test-chat-volume", action="store_true",
                        help="Reduz temporariamente 1 ponto percentual da saída Chat ociosa e restaura.")
    arguments = parser.parse_args()
    try:
        print(json.dumps(test_volume() if arguments.test_chat_volume else summary(),
                         ensure_ascii=False, indent=2))
    except (OSError, KeyError, ValueError, RuntimeError, subprocess.SubprocessError) as exc:
        print(getattr(exc, "stderr", None) or str(exc), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
