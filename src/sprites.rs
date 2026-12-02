//! Sprites e texturas do jogo.
//!
//! Nada aqui é carregado de arquivo: os personagens e objetos são desenhados
//! com "strings de pixels" (1 caractere = 1 pixel, consultando uma paleta) e
//! os tiles de chão são preenchidos de forma procedural. Assim o projeto não
//! depende de nenhum arquivo de imagem externo.

use macroquad::prelude::*;
use std::collections::HashMap;

pub type Pal = HashMap<char, Color>;

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn rgba(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn clear() -> Color {
    Color::new(0.0, 0.0, 0.0, 0.0)
}

/// Cria uma textura a partir de uma função que devolve a cor de cada pixel.
fn make(w: u16, h: u16, mut f: impl FnMut(i32, i32) -> Color) -> Texture2D {
    let mut img = Image::gen_image_color(w, h, clear());
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            img.set_pixel(x as u32, y as u32, f(x, y));
        }
    }
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest); // deixa os pixels quadrados e nítidos
    tex
}

/// Cria uma textura a partir de linhas de texto, usando uma paleta.
fn sprite<S: AsRef<str>>(rows: &[S], pal: &Pal) -> Texture2D {
    let w = rows[0].as_ref().len();
    for row in rows {
        assert_eq!(
            row.as_ref().len(),
            w,
            "sprite com linhas de tamanhos diferentes"
        );
    }
    make(w as u16, rows.len() as u16, |x, y| {
        let row = rows[y as usize].as_ref();
        let ch = row.as_bytes()[x as usize] as char;
        *pal.get(&ch).unwrap_or(&clear())
    })
}

/// Espelha um sprite horizontalmente (para o personagem andar para a esquerda).
fn mirrored(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|r| r.chars().rev().collect()).collect()
}

/// Troca cores de um sprite (para criar variações de personagem).
fn swap(rows: &[&str], swaps: &[(char, char)]) -> Vec<String> {
    rows.iter()
        .map(|r| {
            r.chars()
                .map(|c| {
                    swaps
                        .iter()
                        .find(|(a, _)| *a == c)
                        .map(|(_, b)| *b)
                        .unwrap_or(c)
                })
                .collect()
        })
        .collect()
}

/// Hash determinístico, usado para espalhar detalhes nos tiles.
fn hash(x: i32, y: i32, seed: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ (seed as u32).wrapping_mul(1_442_695_041);
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

// ---------------------------------------------------------------------------
// Paleta
// ---------------------------------------------------------------------------

fn palette() -> Pal {
    [
        ('k', rgba(0x2b, 0x2b, 0x3b)), // contorno
        ('r', rgba(0xd9, 0x4a, 0x4a)), // vermelho (boné / camisa)
        ('s', rgba(0xf6, 0xc9, 0x9f)), // pele
        ('h', rgba(0x5a, 0x3a, 0x22)), // cabelo / bigode
        ('n', rgba(0x4e, 0x2e, 0x18)), // sapatos
        ('b', rgba(0x3d, 0x6f, 0xd6)), // azul (macacão)
        ('y', rgba(0xf2, 0xc9, 0x4c)), // amarelo (botões)
        ('w', rgba(0xff, 0xff, 0xff)), // branco
        ('G', rgba(0x2e, 0x8b, 0x3a)), // verde escuro (folhas)
        ('g', rgba(0x4f, 0xc0, 0x5a)), // verde claro (folhas)
        ('t', rgba(0x6b, 0x42, 0x26)), // marrom (tronco / calça)
        ('o', rgba(0x7a, 0x7a, 0x7a)), // cinza escuro (pedra)
        ('O', rgba(0x9a, 0x9a, 0x9a)), // cinza claro (pedra)
        ('e', rgba(0x3c, 0xb3, 0x5a)), // verde camisa do NPC
        ('S', rgba(0x5f, 0xd3, 0x6a)), // corpo do slime
        ('L', rgba(0x9d, 0xf0, 0xa0)), // brilho do slime
        ('D', rgba(0x3a, 0xa3, 0x47)), // sombra do slime
        ('p', rgba(0xff, 0x7a, 0xb8)), // rosa (raça besta)
        ('q', rgba(0x3a, 0x2a, 0x5a)), // roxo escuro (raça besta)
        ('H', rgba(0x8a, 0x54, 0x33)), // destaque do cabelo
        ('l', rgba(0x3e, 0x24, 0x18)), // couro escuro
        ('f', rgba(0xd2, 0xa8, 0x78)), // pele animal clara
        ('F', rgba(0x9a, 0x70, 0x44)), // pele animal escura
        ('m', rgba(0x8c, 0x8c, 0x9c)), // metal
        ('M', rgba(0x4c, 0x4c, 0x5c)), // sombra do metal
    ]
    .into_iter()
    .collect()
}

// ---------------------------------------------------------------------------
// Personagem (16x16) — '.' = transparente
// ---------------------------------------------------------------------------

const DOWN_0: &[&str] = &[
    "....kkkkkkkk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    ".kkkkkkkkkkkkkk.",
    "..kssssssssssk..",
    ".kssssssssssssk.",
    ".kssksssssskssk.",
    ".kssksssssskssk.",
    ".kssssssssssssk.",
    "..kshhhhhhhhsk..",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    ".krrbbybbybbrrk.",
    ".krrbbbbbbbbrrk.",
    "..knnk....knnk..",
];

const DOWN_1: &[&str] = &[
    "....kkkkkkkk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    ".kkkkkkkkkkkkkk.",
    "..kssssssssssk..",
    ".kssssssssssssk.",
    ".kssksssssskssk.",
    ".kssksssssskssk.",
    ".kssssssssssssk.",
    "..kshhhhhhhhsk..",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    ".krrbbybbybbrrk.",
    ".krrbbbbbbbbrrk.",
    ".knnk......knnk.",
];

const UP_0: &[&str] = &[
    "....kkkkkkkk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..khhhhhhhhhhk..",
    ".khhhhhhhhhhhhk.",
    ".khhhhhhhhhhhhk.",
    ".khhhhhhhhhhhhk.",
    ".khhhhhhhhhhhhk.",
    "..khhhhhhhhhhk..",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    ".krrbbybbybbrrk.",
    ".krrbbbbbbbbrrk.",
    "..knnk....knnk..",
];

const UP_1: &[&str] = &[
    "....kkkkkkkk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..khhhhhhhhhhk..",
    ".khhhhhhhhhhhhk.",
    ".khhhhhhhhhhhhk.",
    ".khhhhhhhhhhhhk.",
    ".khhhhhhhhhhhhk.",
    "..khhhhhhhhhhk..",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    ".krrbbybbybbrrk.",
    ".krrbbbbbbbbrrk.",
    ".knnk......knnk.",
];

const SIDE_0: &[&str] = &[
    "....kkkkkkkk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrkk.",
    "..kkkkkkkkkkkkk.",
    "..kssssssssssk..",
    ".kssssssssssssk.",
    ".kssssssskssssk.",
    ".kssssssskssssk.",
    ".kssssssssssssk.",
    "..kshhhhhhhhhhk.",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    ".krrbbybbybbrrk.",
    ".krrbbbbbbbbrrk.",
    "....knnkknnk....",
];

const SIDE_1: &[&str] = &[
    "....kkkkkkkk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrkk.",
    "..kkkkkkkkkkkkk.",
    "..kssssssssssk..",
    ".kssssssssssssk.",
    ".kssssssskssssk.",
    ".kssssssskssssk.",
    ".kssssssssssssk.",
    "..kshhhhhhhhhhk.",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    ".krrbbybbybbrrk.",
    ".krrbbbbbbbbrrk.",
    "...knnk..knnk...",
];

// ---------------------------------------------------------------------------
// Objetos (16x16)
// ---------------------------------------------------------------------------

const TREE: &[&str] = &[
    ".....kkkkkk.....",
    "...kkGGGGGGkk...",
    "..kGGGGGGGGGGk..",
    ".kGGGGggggGGGGk.",
    ".kGGgggggggGGGk.",
    "kGGGggggggggGGGk",
    "kGGGggggggggGGGk",
    "kGGGGggggggGGGGk",
    "kGGGGGGggGGGGGGk",
    ".kGGGGGGGGGGGGk.",
    ".kGGGGGGGGGGGGk.",
    "..kkGGGGGGGGkk..",
    "....kkkttkkk....",
    "......kttk......",
    "......kttk......",
    ".....kttttk.....",
];

const BUSH: &[&str] = &[
    "................",
    ".....kkkkkk.....",
    "...kkGGGGGGkk...",
    "..kGGGGGGGGGGk..",
    ".kGGGGGGGGGGGGk.",
    "kGGGGGGGGGGGGGGk",
    "kGGGGGGGGGGGGGGk",
    "kGGgggGGGGgggGGk",
    "kGGgggGGGGgggGGk",
    ".kGGGGGGGGGGGGk.",
    "..kkGGGGGGGGkk..",
    "....kkkkkkkk....",
    "................",
    "................",
    "................",
    "................",
];

const ROCK: &[&str] = &[
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    ".....kkkkkk.....",
    "...kkoOOOookk...",
    "..koOOOOOOOOok..",
    ".koOOOOOOOOOOok.",
    ".koooOOOOOOooook",
    "..koooOOOOooook.",
    "...kkkkkkkkkk...",
    "................",
];

// ---------------------------------------------------------------------------
// Slime (16x16), dois quadros: parado e achatado (quique)
// ---------------------------------------------------------------------------

const SLIME_0: &[&str] = &[
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    ".....kkkkkk.....",
    "...kkSSSSSSkk...",
    "..kSSLLSSSSSSk..",
    ".kSSLLSSSSSSSSk.",
    ".kSSSSSSSSSSSSk.",
    "kSSkkSSSSSSkkSSk",
    "kSSkkSSSSSSkkSSk",
    "kSSSSSSSSSSSSSSk",
    "kDSSSSSSSSSSSSDk",
    ".kkkkkkkkkkkkkk.",
];

const SLIME_1: &[&str] = &[
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "....kkkkkkkk....",
    "..kkSSSSSSSSkk..",
    ".kSSLLSSSSSSSSk.",
    "kSSLLSSSSSSSSSSk",
    "kSSkkSSSSSSkkSSk",
    "kSSkkSSSSSSkkSSk",
    "kDSSSSSSSSSSSSDk",
    ".kkkkkkkkkkkkkk.",
];

// ---------------------------------------------------------------------------
// Retrato do bárbaro (24x32): retrato próprio, não é troca de paleta
// ---------------------------------------------------------------------------

const BARBARO: &[&str] = &[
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
];

// ---------------------------------------------------------------------------
// Tiles de chão (gerados proceduralmente)
// ---------------------------------------------------------------------------

fn grass(v: usize) -> Texture2D {
    make(16, 16, |x, y| match hash(x, y, v as i32) % 17 {
        0 => rgba(0x7c, 0xc4, 0x5a),
        1..=3 => rgba(0x5a, 0x9a, 0x3e),
        _ => rgba(0x6a, 0xb0, 0x4c),
    })
}

fn flowers(v: usize) -> Texture2D {
    make(16, 16, |x, y| {
        let base = match hash(x, y, 10 + v as i32) % 17 {
            0 => rgba(0x7c, 0xc4, 0x5a),
            1..=3 => rgba(0x5a, 0x9a, 0x3e),
            _ => rgba(0x6a, 0xb0, 0x4c),
        };
        // duas flores por variante, cada uma em formato de cruz (5 pixels)
        let (f1, c1) = if v == 0 {
            ((4, 5), rgba(0xff, 0x8f, 0xb1))
        } else {
            ((10, 9), rgba(0xff, 0xff, 0xff))
        };
        let (f2, c2) = if v == 0 {
            ((11, 11), rgba(0xff, 0xd1, 0x66))
        } else {
            ((4, 11), rgba(0xff, 0x8f, 0xb1))
        };
        let dist = |p: (i32, i32)| (x - p.0).abs() + (y - p.1).abs();
        match (dist(f1), dist(f2)) {
            (0, _) | (_, 0) => rgba(0xff, 0xe4, 0x80), // centro amarelo
            (1, _) => c1,
            (_, 1) => c2,
            _ => base,
        }
    })
}

fn path(v: usize) -> Texture2D {
    make(16, 16, |x, y| match hash(x, y, 20 + v as i32) % 19 {
        0 => rgba(0xc0, 0x94, 0x56),
        1..=2 => rgba(0xe0, 0xb8, 0x7a),
        3 if v == 1 => rgba(0xb8, 0xb8, 0xb8), // pedrinha
        _ => rgba(0xd4, 0xa8, 0x6a),
    })
}

fn sand() -> Texture2D {
    make(16, 16, |x, y| match hash(x, y, 30) % 13 {
        0 => rgba(0xd8, 0xc5, 0x8a),
        1..=2 => rgba(0xf2, 0xe4, 0xb4),
        _ => rgba(0xe8, 0xd8, 0xa0),
    })
}

fn water(f: usize) -> Texture2D {
    make(16, 16, |x, y| {
        let wave = (x + y * 2 + (f as i32) * 3) % 10;
        if wave < 2 && y % 4 != 0 {
            rgba(0x7a, 0xc8, 0xf4)
        } else if hash(x, y, 40 + f as i32) % 23 == 0 {
            rgba(0x2f, 0x7f, 0xc4)
        } else {
            rgba(0x3a, 0x8f, 0xd8)
        }
    })
}

fn roof() -> Texture2D {
    make(16, 16, |x, y| {
        if y == 0 {
            rgba(0xe8, 0x78, 0x7a)
        } else if y == 15 {
            rgba(0x5a, 0x1c, 0x1e)
        } else if y % 4 == 3 {
            rgba(0x8e, 0x2e, 0x30)
        } else if (x + (y / 4) * 3) % 7 == 0 {
            rgba(0xb0, 0x40, 0x42)
        } else {
            rgba(0xc0, 0x48, 0x4a)
        }
    })
}

fn wall() -> Texture2D {
    make(16, 16, |x, y| {
        if y == 15 {
            rgba(0xc0, 0xa8, 0x80)
        } else if x % 5 == 4 || y == 7 {
            rgba(0xd4, 0xbc, 0x94)
        } else {
            rgba(0xe8, 0xd4, 0xb0)
        }
    })
}

fn door() -> Texture2D {
    make(16, 16, |x, y| {
        if x <= 1 || x >= 14 || y <= 1 {
            rgba(0x4e, 0x2e, 0x18)
        } else if x == 3 || x == 12 || y == 3 {
            rgba(0x5a, 0x34, 0x18)
        } else if x == 11 && y == 8 {
            rgba(0xf2, 0xc9, 0x4c) // maçaneta
        } else if x == 7 || x == 8 {
            rgba(0x6a, 0x40, 0x20)
        } else {
            rgba(0x7a, 0x4a, 0x2a)
        }
    })
}

fn window() -> Texture2D {
    make(16, 16, |x, y| {
        let in_win = (3..=12).contains(&x) && (3..=12).contains(&y);
        if !in_win {
            if x % 5 == 4 {
                rgba(0xd4, 0xbc, 0x94)
            } else {
                rgba(0xe8, 0xd4, 0xb0)
            }
        } else if x == 3 || x == 12 || y == 3 || y == 12 {
            rgba(0xff, 0xff, 0xff)
        } else if x == 7 || y == 7 {
            rgba(0xff, 0xff, 0xff)
        } else if x == 5 && y == 5 {
            rgba(0xdc, 0xf4, 0xff) // brilho no vidro
        } else {
            rgba(0x8e, 0xca, 0xe6)
        }
    })
}

fn fence() -> Texture2D {
    make(16, 16, |x, y| {
        let post = (1..=3).contains(&x) || (12..=14).contains(&x);
        let bar = (4..=5).contains(&y) || (10..=11).contains(&y);
        if post {
            if x == 1 || x == 14 || y == 0 {
                rgba(0x4e, 0x2e, 0x18)
            } else {
                rgba(0x8a, 0x5a, 0x2e)
            }
        } else if bar {
            if y == 4 || y == 10 {
                rgba(0xa8, 0x74, 0x42)
            } else {
                rgba(0x7a, 0x50, 0x28)
            }
        } else {
            clear()
        }
    })
}

/// Moeda girando: 4 quadros com larguras diferentes.
fn coin_frame(rx: f32) -> Texture2D {
    make(16, 16, |x, y| {
        let dx = (x as f32 + 0.5 - 8.0) / rx;
        let dy = (y as f32 + 0.5 - 8.0) / 6.0;
        let d = dx * dx + dy * dy;
        if d > 1.0 {
            return clear();
        }
        if rx > 2.0 && (5..=6).contains(&x) && (4..=5).contains(&y) {
            return rgba(0xff, 0xf2, 0xb0); // brilho
        }
        if d > 0.6 {
            rgba(0xd9, 0xa5, 0x20) // borda
        } else {
            rgba(0xf2, 0xc9, 0x4c) // miolo
        }
    })
}

fn shadow() -> Texture2D {
    make(16, 8, |x, y| {
        let dx = (x as f32 + 0.5 - 8.0) / 8.0;
        let dy = (y as f32 + 0.5 - 4.0) / 4.0;
        if dx * dx + dy * dy <= 1.0 {
            Color::new(0.0, 0.0, 0.0, 0.25)
        } else {
            clear()
        }
    })
}

// ---------------------------------------------------------------------------
// Pacote de texturas
// ---------------------------------------------------------------------------

pub struct Textures {
    pub player_down: [Texture2D; 2],
    pub player_up: [Texture2D; 2],
    pub player_right: [Texture2D; 2],
    pub player_left: [Texture2D; 2],
    pub npc: Texture2D,
    pub santo: Texture2D,
    /// Retratos das raças na tela de escolha (mesma ordem de `race::RACES`).
    pub race_portraits: [Texture2D; 6],
    pub slime: [Texture2D; 2],
    pub grass: [Texture2D; 2],
    pub flowers: [Texture2D; 2],
    pub path: [Texture2D; 2],
    pub sand: Texture2D,
    pub water: [Texture2D; 2],
    pub tree: Texture2D,
    pub bush: Texture2D,
    pub rock: Texture2D,
    pub roof: Texture2D,
    pub wall: Texture2D,
    pub door: Texture2D,
    pub window: Texture2D,
    pub fence: Texture2D,
    pub coin: [Texture2D; 4],
    pub shadow: Texture2D,
}

impl Textures {
    /// Monta todas as texturas. Precisa ser chamado depois de a janela existir.
    pub fn new() -> Self {
        let pal = palette();

        // NPC: mesma base do jogador, com roupa verde e cabelo branco
        let npc_rows = swap(DOWN_0, &[('r', 'e'), ('b', 't'), ('h', 'w')]);
        // Santo: túnica branca com detalhes dourados e barba branca
        let santo_rows = swap(DOWN_0, &[('r', 'w'), ('b', 'y'), ('h', 'w')]);
        // Retratos das raças (ordem de race::RACES): humano é o sprite base
        let anao_rows = swap(DOWN_0, &[('r', 'h'), ('b', 'y'), ('h', 'w')]);
        let elfo_rows = swap(DOWN_0, &[('r', 'g'), ('b', 'e'), ('h', 'y')]);
        let besta_rows = swap(DOWN_0, &[('r', 'p'), ('b', 'q'), ('h', 'p')]);
        let left_0 = mirrored(SIDE_0);
        let left_1 = mirrored(SIDE_1);

        Textures {
            player_down: [sprite(DOWN_0, &pal), sprite(DOWN_1, &pal)],
            player_up: [sprite(UP_0, &pal), sprite(UP_1, &pal)],
            player_right: [sprite(SIDE_0, &pal), sprite(SIDE_1, &pal)],
            player_left: [sprite(&left_0, &pal), sprite(&left_1, &pal)],
            npc: sprite(&npc_rows, &pal),
            santo: sprite(&santo_rows, &pal),
            race_portraits: [
                sprite(DOWN_0, &pal),
                sprite(&anao_rows, &pal),
                sprite(&elfo_rows, &pal),
                sprite(BARBARO, &pal),
                sprite(&besta_rows, &pal),
                sprite(DOWN_0, &pal), // "???" é desenhado como silhueta
            ],
            slime: [sprite(SLIME_0, &pal), sprite(SLIME_1, &pal)],
            grass: [grass(0), grass(1)],
            flowers: [flowers(0), flowers(1)],
            path: [path(0), path(1)],
            sand: sand(),
            water: [water(0), water(1)],
            tree: sprite(TREE, &pal),
            bush: sprite(BUSH, &pal),
            rock: sprite(ROCK, &pal),
            roof: roof(),
            wall: wall(),
            door: door(),
            window: window(),
            fence: fence(),
            coin: [
                coin_frame(5.0),
                coin_frame(3.0),
                coin_frame(1.0),
                coin_frame(3.0),
            ],
            shadow: shadow(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_tem_formato_16x16() {
        for s in [DOWN_0, DOWN_1, UP_0, UP_1, SIDE_0, SIDE_1, TREE, BUSH, ROCK, SLIME_0, SLIME_1] {
            assert_eq!(s.len(), 16, "altura errada");
            for row in s {
                assert_eq!(row.len(), 16, "linha com largura errada: {:?}", row);
            }
        }
    }

    #[test]
    fn retrato_do_barbaro_tem_formato_24x32() {
        assert_eq!(BARBARO.len(), 32);
        for row in BARBARO {
            assert_eq!(row.len(), 24, "linha com largura errada: {:?}", row);
        }
    }

    #[test]
    fn paleta_cobre_todos_os_caracteres() {
        let pal = palette();
        for s in [DOWN_0, UP_0, SIDE_0, TREE, BUSH, ROCK, SLIME_0, SLIME_1, BARBARO] {
            for row in s {
                for ch in row.chars() {
                    assert!(ch == '.' || pal.contains_key(&ch), "cor ausente para {:?}", ch);
                }
            }
        }
    }
}
