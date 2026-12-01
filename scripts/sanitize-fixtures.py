#!/usr/bin/env python3
"""Replace private values in recordings from the router board.

In plain words: the fixtures in packages/router/fixtures/board/ are real
outputs recorded on the owner's board. Before they are committed, every
value that says something about the owner or the board must be swapped
for a harmless stand-in: hardware (MAC) addresses, the board's host name,
connection ids, the Tailscale network's name. This script does that the
same way every time, so a new recording is cleaned like the old ones, and
the test `programs::private_values` (packages/router/src/programs/mod.rs)
fails if anything is left.

What it replaces, in every file of the folder:

- every MAC address that is not already a stand-in becomes the next free
  02:00:00:00:00:NN (locally administered), the same one everywhere;
- an interface name made from a MAC (wlx..., enx...) becomes wlx/enx
  followed by 020000000 and three hex digits, the same one everywhere;
- every UUID becomes 00000000-0000-4000-8000-0000000000NN;
- a Tailscale network name (<name>.ts.net) becomes example.ts.net;
- with --host-name NEW: the board's host name (the first line of
  hostname.txt) becomes NEW, wherever it is a whole word;
- with --private FILE: each line "real<TAB>stand-in" of FILE is replaced
  as written, before anything else (so a radio keeps the stand-in other
  recordings already give it). Keep FILE outside the repository: it holds
  the real values.

Global IP addresses and e-mail addresses are not guessed at: they are
listed at the end, to replace by hand (or to add to the test's list of
public services, with why).

It only reports, unless --write is given. Run it as

    python3 -I scripts/sanitize-fixtures.py packages/router/fixtures/board
    python3 -I scripts/sanitize-fixtures.py --write packages/router/fixtures/board

Standard library only; it never sends anything anywhere.
"""

import argparse
import ipaddress
import pathlib
import re
import sys

MAC = re.compile(r"(?<![0-9A-Fa-f:])(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}(?![0-9A-Fa-f:])")
MAC_NAME = re.compile(r"\b(wlx|enx)([0-9a-f]{12})\b")
UUID = re.compile(r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b")
TAILNET = re.compile(r"\.([a-z0-9-]+)\.ts\.net\b")
EMAIL = re.compile(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b")
UNIT_SUFFIXES = (".service", ".timer", ".socket", ".target", ".mount", ".path")
IPV4 = re.compile(r"\b(?:\d{1,3}\.){3}\d{1,3}\b")

# Stand-ins that are already safe, and stay as they are.
STAND_IN_MAC = re.compile(r"^02:00:00:00:00:[0-9a-f]{2}$")
DOCUMENTATION_MAC = re.compile(r"^00:00:5e:00:53:[0-9a-f]{2}$")  # RFC 7042
SPECIAL_MACS = {"00:00:00:00:00:00", "ff:ff:ff:ff:ff:ff"}
STAND_IN_UUID = re.compile(r"^00000000-0000-4000-8000-0000000000[0-9a-f]{2}$")
STAND_IN_NAME_HEX = re.compile(r"^020000000[0-9a-f]{3}$")
STAND_IN_TAILNET = "example"


class StandIns:
    """One stand-in per real value, the same in every file."""

    def __init__(self, texts):
        self.macs = {}
        self.names = {}
        self.uuids = {}
        joined = "\n".join(texts).lower()
        self.used_macs = {m for m in MAC.findall(joined) if STAND_IN_MAC.match(m)}
        self.used_names = {h for _, h in MAC_NAME.findall(joined) if STAND_IN_NAME_HEX.match(h)}
        self.used_uuids = {u for u in UUID.findall(joined) if STAND_IN_UUID.match(u)}

    def mac(self, real):
        real = real.lower()
        if STAND_IN_MAC.match(real) or DOCUMENTATION_MAC.match(real) or real in SPECIAL_MACS:
            return real
        if real not in self.macs:
            self.macs[real] = next_free("02:00:00:00:00:{:02x}", self.used_macs, 0xFF)
        return self.macs[real]

    def name_hex(self, real):
        if STAND_IN_NAME_HEX.match(real):
            return real
        if real not in self.names:
            self.names[real] = next_free("020000000{:03x}", self.used_names, 0xFFF)
        return self.names[real]

    def uuid(self, real):
        if STAND_IN_UUID.match(real):
            return real
        if real not in self.uuids:
            self.uuids[real] = next_free("00000000-0000-4000-8000-0000000000{:02x}", self.used_uuids, 0xFF)
        return self.uuids[real]


def next_free(shape, used, most):
    for number in range(1, most + 1):
        candidate = shape.format(number)
        if candidate not in used:
            used.add(candidate)
            return candidate
    sys.exit("ran out of stand-ins for " + shape)


def private_pairs(path):
    """Lines "real<TAB>stand-in" from a file kept outside the repository."""
    pairs = []
    for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines():
        if line.strip() and not line.startswith("#"):
            real, _, stand_in = line.partition("\t")
            if not stand_in:
                sys.exit("each line of the private file is: real value, a tab, its stand-in")
            pairs.append((real, stand_in))
    return pairs


def clean(text, stand_ins, host, pairs):
    # The owner's own pairs first, so a value whose stand-in is already
    # chosen (a radio's MAC address, as other recordings show it) keeps it.
    for real, stand_in in pairs:
        text = text.replace(real, stand_in)
    text = MAC.sub(lambda m: stand_ins.mac(m.group(0)), text)
    text = MAC_NAME.sub(lambda m: m.group(1) + stand_ins.name_hex(m.group(2)), text)
    text = UUID.sub(lambda m: stand_ins.uuid(m.group(0)), text)
    text = TAILNET.sub("." + STAND_IN_TAILNET + ".ts.net", text)
    if host:
        real, stand_in = host
        text = re.sub(r"(?<![A-Za-z0-9-])" + re.escape(real) + r"(?![A-Za-z0-9-])", stand_in, text)
    return text


def left_for_a_person(name, text):
    """Global addresses and e-mail addresses, which are not guessed at."""
    found = []
    for word in sorted(set(IPV4.findall(text))):
        try:
            if ipaddress.ip_address(word).is_global:
                found.append(f"{name}: global address {word}")
        except ValueError:
            pass
    for email in sorted(set(EMAIL.findall(text))):
        if not email.endswith(UNIT_SUFFIXES):
            found.append(f"{name}: e-mail address {email}")
    return found


def main():
    parser = argparse.ArgumentParser(description="Replace private values in board recordings.")
    parser.add_argument("folder", help="the folder of recordings, e.g. packages/router/fixtures/board")
    parser.add_argument("--write", action="store_true", help="change the files (without it, only report)")
    parser.add_argument("--host-name", help="the stand-in for the board's host name (the first line of hostname.txt)")
    parser.add_argument("--private", help="a file outside the repository: one 'real<TAB>stand-in' per line")
    options = parser.parse_args()

    folder = pathlib.Path(options.folder)
    files = sorted(p for p in folder.iterdir() if p.is_file())
    texts = {p: p.read_text(encoding="utf-8") for p in files}
    stand_ins = StandIns(texts.values())
    host = None
    if options.host_name:
        real = texts.get(folder / "hostname.txt", "").splitlines()
        real = [line.strip() for line in real if line.strip() and not line.startswith("#")]
        if real and real[0] != options.host_name:
            host = (real[0], options.host_name)
    pairs = private_pairs(options.private) if options.private else []

    changed = 0
    for path, text in texts.items():
        cleaned = clean(text, stand_ins, host, pairs)
        if cleaned != text:
            changed += 1
            print(f"{'cleaned' if options.write else 'would clean'}: {path.name}")
            if options.write:
                path.write_text(cleaned, encoding="utf-8")
    for line in (f for path, text in texts.items() for f in left_for_a_person(path.name, clean(text, stand_ins, host, pairs))):
        print("check by hand:", line)
    print(f"{changed} file(s) {'cleaned' if options.write else 'to clean'}; "
          f"{len(stand_ins.macs)} MAC, {len(stand_ins.names)} interface name, {len(stand_ins.uuids)} UUID stand-in(s).")


if __name__ == "__main__":
    main()
