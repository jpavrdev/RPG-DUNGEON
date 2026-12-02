"""Mostra o conteúdo de um save do jogo (tabelas, colunas e registros).

Uso: python tools/inspecionar_banco.py [caminho_do_banco]
Sem caminho, mostra o slot 1 (saves/slot_1.db).
"""
import sqlite3
import sys

path = sys.argv[1] if len(sys.argv) > 1 else "saves/slot_1.db"
conn = sqlite3.connect(path)

tables = [r[0] for r in conn.execute(
    "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")]
print("Tabelas:", ", ".join(tables))
print()

for table in ("player", "npc", "collected_coin", "item", "player_item", "equipment", "player_essence", "player_essence_equipped"):
    if table not in tables:
        continue
    cols = [r[1] for r in conn.execute(f"PRAGMA table_info({table})")]
    print(f"{table}  ({', '.join(cols)})")
    rows = conn.execute(f"SELECT * FROM {table}").fetchall()
    if not rows:
        print("   (vazia)")
    for row in rows:
        print("  ", row)
    print()
