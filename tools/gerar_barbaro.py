"""Gera o retrato pixel art do bárbaro (24x32) e imprime no formato de sprites.rs."""
# Paleta: k contorno | h/H cabelo | s/S pele | l/L couro | f/F pele animal
#         m/M/w metal | t cabo | . transparente
ROWS = [
    "........................",
    "............kk...kk.....",
    ".kkkkkk...kkkkkkkkkk....",
    "kmwwmmmk..khhhhhhhhhk...",
    "kmwwmmmk..khHHhhhhhhk...",
    "kmmmmmmk..khHhhhhhhhk...",
    "kmmmmmMk..khhhhhhhhhk...",
    ".kmmmmMk..ksssssssssk...",
    "..kmmmMk..kshkkhkkhsk...",
    "...kkkkk..ksssksskssk...",
    "..........ksssssssssk...",
    "..........kssskkksssk...",
    "..........kSssssssSsk...",
    "...........ksssssssk....",
    "........kksssssssssskk..",
    ".......kssssssssssllssk.",
    "..kttkkkkssssssssslLssk.",
    "..kttksssssssssssslLsssk",
    "..ksskssssSSsssslLssssk.",
    "..kssk..ksSsssslLsssssk.",
    "..kttk..kssssslLssssk...",
    "..kttk..ksssslLsssssk...",
    "..kttk...ksllsssssssk...",
    "..kttk...kllllllllllk...",
    "..kttk...kfFffFffFffk...",
    "..kkkk...kfFffFffFffk...",
    ".........kfFffFffFffk...",
    ".........kkkkkkkkkkkk...",
    ".........kssk..ksssk....",
    ".........kssk..ksssk....",
    "........kFFFk..kFFFk....",
    "........kkkkk..kkkkk....",
]
W = 24
for i, row in enumerate(ROWS):
    assert len(row) == W, f"linha {i} tem {len(row)} caracteres: {row!r}"
assert len(ROWS) == 32
print("ok: 24x32")
print()
print("const BARBARO: &[&str] = &[")
for row in ROWS:
    print(f'    "{row}",')
print("];")
