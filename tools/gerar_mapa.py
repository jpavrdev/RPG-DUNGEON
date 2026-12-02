"""Gera o mapa ASCII do jogo (40x26) e imprime no formato de array Rust."""
import random

random.seed(7)
W, H = 40, 26
g = [['.' for _ in range(W)] for _ in range(H)]

# --- borda de árvores -------------------------------------------------------
for x in range(W):
    g[0][x] = 'T'
    g[H - 1][x] = 'T'
for y in range(H):
    g[y][0] = 'T'
    g[y][W - 1] = 'T'

# --- lago com faixa de areia ------------------------------------------------
for y in range(15, 23):
    for x in range(4, 13):
        g[y][x] = 's'
for y in range(16, 22):
    for x in range(5, 12):
        g[y][x] = '~'

# --- casa -------------------------------------------------------------------
for x in range(24, 32):
    g[4][x] = 'R'
    g[5][x] = 'R'
    for y in (6, 7, 8):
        g[y][x] = 'H'
g[8][27] = 'D'
g[7][25] = 'W'
g[7][30] = 'W'

# --- caminho ----------------------------------------------------------------
for y in range(9, 15):
    g[y][27] = '#'
for x in range(13, 28):
    g[14][x] = '#'
for y in range(14, 20):
    g[y][13] = '#'
for x in range(27, 36):
    g[14][x] = '#'

# --- jardim cercado ---------------------------------------------------------
for x in range(32, 38):
    g[17][x] = 'f'
    g[21][x] = 'f'
for y in range(17, 22):
    g[y][32] = 'f'
    g[y][37] = 'f'
g[17][34] = '.'          # abertura da cerca
for y in range(18, 21):
    for x in range(33, 37):
        g[y][x] = ','

# --- bosques de árvores -----------------------------------------------------
clusters = [
    (2, 2, 7, 6), (14, 2, 20, 6), (33, 2, 37, 6),
    (2, 8, 5, 13), (10, 9, 13, 13), (16, 17, 21, 22),
    (22, 20, 27, 23), (33, 23, 37, 24), (35, 8, 38, 12),
    (6, 8, 8, 12),
]
for (x0, y0, x1, y1) in clusters:
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            if g[y][x] == '.' and random.random() < 0.75:
                g[y][x] = 'T'

# --- arbustos, pedras e flores ---------------------------------------------
for y in range(1, H - 1):
    for x in range(1, W - 1):
        if g[y][x] != '.':
            continue
        r = random.random()
        if r < 0.025:
            g[y][x] = 'b'
        elif r < 0.035:
            g[y][x] = 'o'
        elif r < 0.16:
            g[y][x] = ','

# --- moedas -----------------------------------------------------------------
coins = [(27, 11), (27, 13), (24, 14), (21, 14), (18, 14), (15, 14), (13, 16), (13, 18)]
for (x, y) in coins:
    g[y][x] = 'C'

# --- NPC e jogador ----------------------------------------------------------
g[13][18] = 'N'
g[16][22] = 'P'

# --- validação e impressão --------------------------------------------------
for row in g:
    assert len(row) == W, len(row)
assert len(g) == H

print('pub const MAP: &[&str] = &[')
for row in g:
    print(f'    "{"".join(row)}",')
print('];')
