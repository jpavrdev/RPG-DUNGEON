//! Mapa em tiles: leitura do ASCII, colisão e desenho do chão.
//!
//! Legenda do mapa:
//!   .  grama        ,  flores      #  trilha      s  areia
//!   ~  água         T  árvore      b  arbusto     o  pedra
//!   R  telhado      H  parede      D  porta       W  janela
//!   f  cerca        C  moeda       P  jogador     N  NPC

use crate::sprites::Textures;
use macroquad::prelude::*;

/// Tamanho de cada tile, em pixels do jogo.
pub const TILE: f32 = 16.0;

pub const MAP: &[&str] = &[
    "TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT",
    "T...,..........b..b.........,..........T",
    "T.TTTTTT......TTTTTTT.......,,.,.T,.TT.T",
    "T.TTTTTT,..,..TTTTT.T............TTTb..T",
    "TbT.TTT..,...,TTT.TT,..,RRRRRRRR.TTTTT.T",
    "T.TT.T,T...,,.TT.TTTT,..RRRRRRRR.TTT,T.T",
    "T,TTT.TT.....,.T.TTTT,.,HHHHHHHH.TT.TT.T",
    "T.....b.b.....,.........HWHHHHWH.....,,T",
    "T,T...TTT,.......,......HHHDHHHH...bTT.T",
    "T.TTT.T.T.TTb.,.,b.........#..,..,.T..TT",
    "T..TTTT,T...TT.......o,.,..#....b..T.TTT",
    "T.TTTT.,T.TTTT.,...........C.,,....TTb,T",
    "T.TTTTTTT.TTTT......,....b.#.......T.,TT",
    "T..TTT,...TTTT....Nb...,...Cb..,.......T",
    "T....,,......##C##C##C##C###########...T",
    "T...sssssssss#....,.....,.,............T",
    "T...s~~~~~~~sC....,.,.P..........,..,..T",
    "T...s~~~~~~~s#..T.TTTT...bo....bff.fff.T",
    "T...s~~~~~~~sC.,TT,.TT.......,..f,,,,f.T",
    "T..,s~~~~~~~s#..TTTT.T,,.....b..f,,,,f.T",
    "T...s~~~~~~~s...T.TTTT.b...T....f,,,,foT",
    "T...s~~~~~~~s...T..TTTTTTTTT....ffffff.T",
    "T...sssssssss...T.T.TTTT.T,...,,,......T",
    "T....o.....b...,......,TTTTT.....T.oTT.T",
    "T..,o,............b....b..........TT...T",
    "TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Grass,
    Flowers,
    Path,
    Sand,
    Water,
    Tree,
    Bush,
    Rock,
    Roof,
    Wall,
    Door,
    Window,
    Fence,
}

impl Tile {
    /// Tiles que o jogador não consegue atravessar.
    pub fn is_solid(self) -> bool {
        matches!(
            self,
            Tile::Water
                | Tile::Tree
                | Tile::Bush
                | Tile::Rock
                | Tile::Roof
                | Tile::Wall
                | Tile::Door
                | Tile::Window
                | Tile::Fence
        )
    }

    /// Tiles desenhados por cima do chão, com ordenação de profundidade.
    pub fn is_object(self) -> bool {
        matches!(
            self,
            Tile::Tree
                | Tile::Bush
                | Tile::Rock
                | Tile::Roof
                | Tile::Wall
                | Tile::Door
                | Tile::Window
                | Tile::Fence
        )
    }
}

pub struct Map {
    pub width: usize,
    pub height: usize,
    tiles: Vec<Tile>,
    /// Posições (coluna, linha) das moedas no mapa.
    pub coins: Vec<(usize, usize)>,
    pub player_start: (usize, usize),
    pub npc_pos: (usize, usize),
}

impl Map {
    pub fn new() -> Self {
        let height = MAP.len();
        let width = MAP[0].len();
        let mut tiles = Vec::with_capacity(width * height);
        let mut coins = Vec::new();
        let mut player_start = (1, 1);
        let mut npc_pos = (2, 2);

        for (ty, row) in MAP.iter().enumerate() {
            assert_eq!(row.len(), width, "linha {} do mapa com tamanho errado", ty);
            for (tx, ch) in row.chars().enumerate() {
                let tile = match ch {
                    'C' => {
                        coins.push((tx, ty));
                        Tile::Path
                    }
                    'P' => {
                        player_start = (tx, ty);
                        Tile::Grass
                    }
                    'N' => {
                        npc_pos = (tx, ty);
                        Tile::Grass
                    }
                    '.' => Tile::Grass,
                    ',' => Tile::Flowers,
                    '#' => Tile::Path,
                    's' => Tile::Sand,
                    '~' => Tile::Water,
                    'T' => Tile::Tree,
                    'b' => Tile::Bush,
                    'o' => Tile::Rock,
                    'R' => Tile::Roof,
                    'H' => Tile::Wall,
                    'D' => Tile::Door,
                    'W' => Tile::Window,
                    'f' => Tile::Fence,
                    other => panic!("caractere desconhecido no mapa: {:?}", other),
                };
                tiles.push(tile);
            }
        }

        Map {
            width,
            height,
            tiles,
            coins,
            player_start,
            npc_pos,
        }
    }

    pub fn width_px(&self) -> f32 {
        self.width as f32 * TILE
    }

    pub fn height_px(&self) -> f32 {
        self.height as f32 * TILE
    }

    /// Consulta um tile por coordenadas de tile. Fora do mapa é sólido.
    pub fn is_solid(&self, tx: i32, ty: i32) -> bool {
        if tx < 0 || ty < 0 || tx >= self.width as i32 || ty >= self.height as i32 {
            return true;
        }
        self.tiles[ty as usize * self.width + tx as usize].is_solid()
    }

    /// Desenha o chão (grass, trilha, areia, água e flores).
    pub fn draw_ground(&self, tex: &Textures, time: f32) {
        let water_frame = ((time * 3.0) as usize) % 2;
        for ty in 0..self.height {
            for tx in 0..self.width {
                let tile = self.tiles[ty * self.width + tx];
                let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
                let v = (tx * 7 + ty * 13) % 2;
                let texture = match tile {
                    Tile::Flowers => &tex.flowers[v],
                    Tile::Path => &tex.path[v],
                    Tile::Sand => &tex.sand,
                    Tile::Water => &tex.water[water_frame],
                    _ => &tex.grass[v],
                };
                draw_texture(texture, x, y, WHITE);
            }
        }
    }

    /// Objetos que ficam por cima do chão: (x, y, y_de_ordenação, tile).
    pub fn objects(&self) -> Vec<(f32, f32, f32, Tile)> {
        let mut out = Vec::new();
        for ty in 0..self.height {
            for tx in 0..self.width {
                let tile = self.tiles[ty * self.width + tx];
                if tile.is_object() {
                    out.push((
                        tx as f32 * TILE,
                        ty as f32 * TILE,
                        ty as f32 * TILE + TILE,
                        tile,
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapa_e_consistente() {
        let map = Map::new();
        assert_eq!(map.width, 40);
        assert_eq!(map.height, 26);
        assert_eq!(map.coins.len(), 8);
        assert!(!map.is_solid(map.player_start.0 as i32, map.player_start.1 as i32));
        assert!(!map.is_solid(map.npc_pos.0 as i32, map.npc_pos.1 as i32));
    }
}
