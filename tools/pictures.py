"""Fixes the item pictures the trainer packs in previews.bin.

  python tools/pictures.py            drop the stand-in pictures that show the wrong weapon
  python tools/pictures.py <folder>   the same, then put in <folder>/<name>.jpg|png|webp
                                      for every weapon listed in WEAPONS below

Always starts from private-data/previews.bin (the untouched original) and writes
the trainer's working copy, so it can be run again after every trainer update.
Pictures are other people's work: for your own use, never for a public upload.
"""
import collections, hashlib, pathlib, struct, sys, zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "private-data/src/previews.bin"
TARGET = ROOT / "engine/CptnTrainer-src/Trainer src/CptnTrainer-menu/src/previews.bin"

# Weapon id: the picture's file name (without its ending).
WEAPONS = {
    "F6A49C8C": "shrewsbury-hobo-v2",  # Shrewsbury Hobo
    "63701876": "duke-1922",  # Duke 1922
    "29EB8AE0": "fairview-kalinga-50",  # Fairview Kalinga .50
    "B46F4EFE": "girardi-es18",  # Girardi ES18
    "362C337E": "girardi-es9-v2",  # Girardi ES9
    "5875B5DC": "klose-k17",  # Klose K17
    "58A6DAA2": "klose-k17-mcd",  # Klose K17 MCD
    "9FCAD864": "schlamm-drx",  # Schlamm DRX
    "A0F6D6A7": "scorpio-nipper-38",  # Scorpio Nipper .38
    "63900E61": "duke-mustang-357-v2",  # Duke Mustang .357
    "B0942FB7": "hawk-little-38-v2",  # Hawk & Little .38
    "796A1F2A": "morgan-revolver",  # Hawk & Little Morgan
    "A96D4140": "scorpio-akulus",  # Scorpio Akulus
    "40C2BFB8": "wortham-wcr1-v2",  # Wortham WCR1
    "78F78BAD": "adb-pd-90",  # AdB PD-90
    "5EA6E528": "bzi-vatra",  # BZI Vatra
    "3B209582": "deever-tech-dsg",  # Deever Tech DSG
    "42A2194A": "schlamm-dw-9",  # Schlamm DW-9
    "9B877501": "vom-feuer-vf5",  # Vom Feuer VF5
    "EDDA1BF8": "vom-feuer-vf5c",  # Vom Feuer VF5C
    "241C85A2": "wortham-w-10",  # Wortham W-10
    "817F229B": "zhang-wu-type-9",  # Zhang Wu Type 9
    "73C0E6BD": "fortune-son-gorse-425-v2",  # Fortune & Son Gorse 425
    "F238661C": "fortune-son-moreland-850",  # Fortune & Son Moreland 850
    "2E40179C": "girardi-az1200",  # Girardi AZ1200
    "A4C51AAE": "girardi-super400",  # Girardi Super400
    "218CBD7D": "girardi-verro",  # Girardi Verro
    "8A47693C": "goodwin-comshot-12",  # Goodwin Comshot 12
    "62315124": "kozlov-kvga-12",  # Kozlov KVGA-12
    "6EE185AC": "mason-keen-longshot",  # Mason & Keen Longshot
    "DD26FA33": "mason-keen-shortstraw",  # Mason & Keen Shortstraw
    "3A7F4DE1": "shrewsbury-drifter-v2",  # Shrewsbury Drifter
    "D20C3144": "adb-fra",  # AdB FRA
    "298D4E30": "556",  # Duke 556
    "1CDD313E": "hillinger-heathen",  # Hillinger Heathen
    "01B42DD9": "kozlov-hind",  # Kozlov Hind
    "5DD5E66D": "kozlov-kz-59",  # Kozlov KZ-59
    "B371B958": "vom-feuer-vf-g1",  # Vom Feuer VF-G1
    "E685E32F": "hawk-little-mediator",  # Hawk & Little Mediator
    "ACBF3E81": "hillinger-m306",  # Hillinger M306
    "CF339C0D": "hillinger-m306-tmr",  # Hillinger M306 TMR
    "77080F3E": "wortham-w-14",  # Wortham W-14
    "5694B416": "w-22",  # Wortham W-22
    "F6F083A9": "fairview-ff-50",  # Fairview FF-50
    "2F824957": "fairview-ff-sr",  # Fairview FF-SR
    "13A8DC79": "fortune-son-laird-350",  # Fortune & Son Laird 350
    "3DB03763": "shrewsbury-sm-69",  # Shrewsbury SM-69
    "C4E9D4ED": "shrewsbury-sms-01",  # Shrewsbury SMS-01
    "D1882243": "adb-m350",  # AdB M350
    "F2FB85F4": "lmg-6",  # Goodwin LMG 6
    "9C7767FE": "arras-bullhead-speargun",  # Arras Bullhead
    "7115D13A": "glr40",  # Deever Tech GLR40
    "1FEF3CBD": "hauners-h-at",  # Hauners H-AT
    "9A605B86": "hillinger-boomer",  # Hillinger Boomer
    "82ACE2D4": "flash-grenade",  # Flash Grenade
    "C24E18BF": "frag-grenade",  # Frag Grenade
    "517AB3F0": "molotov",  # Molotov
    "25EAE03C": "sticky-bomb",  # Sticky Bomb
    "CECD88AB": "arras-flasher",  # Arras Flasher
    "F591E1D5": "coil-shocker",  # Coil Shocker
    "A856495A": "aluminum-bat",  # Aluminum Bat
    "29E48687": "baseball-bat",  # Baseball Bat
    "304358ED": "baton",  # Baton
    "E9578D10": "brass-knuckles",  # Brass Knuckles
    "8D6185FC": "bushcraft-knife",  # Bushcraft Knife
    "98E79C22": "chefs-knife",  # Chef's Knife
    "F59F9D17": "hammer",  # Claw Hammer
    "D5B28DE0": "cleaver",  # Cleaver
    "92B24A47": "club-hammer",  # Club Hammer
    "4969611C": "combat-knife",  # Combat Knife
    "D39BACD9": "crowbar",  # Crowbar
    "EC26DA4A": "diving-knife",  # Diving Knife
    "BB98E9A9": "edc-knife",  # EDC Knife
    "1F1A340C": "fillet-knife",  # Fillet Knife
    "6B992EEE": "hunting-knife",  # Hunting Knife
    "ED6E6008": "machete",  # Machete
    "72E7B75C": "mallet",  # Mallet
    "2EDAFB4B": "pipe",  # Pipe
    "DC972F17": "pipe-wrench",  # Pipe Wrench
    "25DCBACC": "pool-cue",  # Pool Cue
    "FB1F3128": "shovel",  # Shovel
    "027DF103": "sledgehammer",  # Sledgehammer
    "44B3E022": "spade",  # Spade
    "A17B7528": "survival-knife",  # Survival Knife
    "3DEF9F33": "switchblade",  # Switchblade
    "C64CC482": "torque-wrench",  # Torque Wrench
    "8A545EC9": "vegetable-knife",  # Vegetable Knife
    "6531E559": "wrench-2",  # Wrench
    "665A20B5": "basketball",  # Basketball
    "B77A8708": "easter-egg",  # Easter Egg
    "300AEA9F": "football",  # Football
    "9BFBEA47": "mini-football",  # Mini Football
    "7B806ACE": "tennis-racket",  # Tennis Racket
    "C35C9BF1": "volleyball",  # Volleyball
    "48281305": "wheee-disc-4",  # Wheee Disc
    "A2FB1CAE": "gas-can",  # Gas Can
}
# Of the pictures several weapons share, the ones that do show the weapon.
RIGHT = {"D39BACD9", "F59F9D17", "300AEA9F", "9BFBEA47"}


def read(raw):
    assert raw[:4] == b"CPV1", "not a picture pack"
    out, at = {}, 8
    for _ in range(struct.unpack_from("<I", raw, 4)[0]):
        n = raw[at]
        key = raw[at + 1 : at + 1 + n].decode()
        at += 1 + n
        w, h, size = struct.unpack_from("<HHI", raw, at)
        out[key] = (w, h, raw[at + 8 : at + 8 + size])
        at += 8 + size
    return out


def main():
    pack = read(SOURCE.read_bytes())
    shared = collections.defaultdict(list)
    for key, (_, _, data) in pack.items():
        if key.startswith("gm.weapon_"):
            shared[hashlib.sha256(data).digest()].append(key)
    wrong = [k for g in shared.values() if len(g) > 1 for k in g if k[10:] not in RIGHT]
    for key in wrong:
        del pack[key]
    put, missing = 0, []
    if len(sys.argv) > 1:
        from PIL import Image  # only needed to read new pictures

        folder = pathlib.Path(sys.argv[1])
        for wid, name in WEAPONS.items():
            file = next((f for e in ("png", "jpg", "webp") if (f := folder / f"{name}.{e}").is_file()), None)
            if not file:
                missing.append(name)
                continue
            im = Image.open(file).convert("RGBA")
            im.thumbnail((480, 320))
            pack[f"gm.weapon_{wid}"] = (*im.size, zlib.compress(im.tobytes(), 9))
            put += 1
    out = bytearray(b"CPV1" + struct.pack("<I", len(pack)))
    for key in sorted(pack):
        w, h, data = pack[key]
        out += bytes([len(key)]) + key.encode() + struct.pack("<HHI", w, h, len(data)) + data
    TARGET.write_bytes(out)
    assert read(bytes(out)) == pack
    print(f"{len(wrong)} wrong pictures removed, {put} new ones put in, {len(pack)} in the pack")
    if missing:
        print("not in the folder:", ", ".join(missing))


main()
