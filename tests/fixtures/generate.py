"""Generate only inert, synthetic JAR fixtures containing metadata and no classes."""
import json
from pathlib import Path
from zipfile import ZipFile

mods = Path(__file__).resolve().parent / "minecraft" / "mods"
mods.mkdir(parents=True, exist_ok=True)
for name, mod_id in {"renombrado.jar": "meteor-client", "muestra-wurst.jar": "wurst",
                     "otra-muestra.jar.disabled": "liquidbounce",
                     "copia_meteor-client-local.jar": "fixture-neutral",
                     "meteorist-26.3-2.jar": "fixture-neutral"}.items():
    with ZipFile(mods / name, "w") as jar:
        jar.writestr("fabric.mod.json", json.dumps({"schemaVersion": 1, "id": mod_id}))
(mods / "corrupto.jar").write_text("Muestra sintética. Este archivo no es un ZIP.", encoding="utf-8")
