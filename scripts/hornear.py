"""Wrapper fino: equivale a `python -m pegcraft hornear ...` (un fotograma -> scene_ir.json con el horneador `bake2`)."""
import sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from pegcraft.__main__ import main
sys.exit(main(["hornear", *sys.argv[1:]]))
