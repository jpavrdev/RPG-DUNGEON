//! Jogador: movimento nas quatro direções, animação e colisão com o mapa.

use crate::db::{ItemStats, PlayerSave};
use crate::enemy::essence_bonus;
use crate::map::{Map, TILE};
use crate::race::race;
use crate::sprites::Textures;
use macroquad::prelude::*;

const SPEED: f32 = 72.0; // pixels por segundo
const COLL_X: f32 = 3.0; // caixa de colisão (um pouco menor que o sprite)
const COLL_Y: f32 = 5.0;
const COLL_W: f32 = 10.0;
const COLL_H: f32 = 11.0;

/// Sobreposição estrita: só conta se um retângulo realmente entrar no outro.
/// (Rect::overlaps considera bordas que apenas se tocam, o que faria o
/// jogador "grudar" ao deslizar pela lateral de um obstáculo.)
pub(crate) fn hits(a: &Rect, b: &Rect) -> bool {
    let e = 0.01;
    a.x < b.right() - e && a.right() > b.x + e && a.y < b.bottom() - e && a.bottom() > b.y + e
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Down,
    Up,
    Left,
    Right,
}

impl Dir {
    pub fn as_str(self) -> &'static str {
        match self {
            Dir::Down => "down",
            Dir::Up => "up",
            Dir::Left => "left",
            Dir::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<Dir> {
        match s {
            "down" => Some(Dir::Down),
            "up" => Some(Dir::Up),
            "left" => Some(Dir::Left),
            "right" => Some(Dir::Right),
            _ => None,
        }
    }
}

/// Bônus permanente que as essências equipadas dão ao personagem.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EssenceBonus {
    pub max_hp: i64,
    pub attack: i64,
    pub defense: i64,
    pub physical: i64,
    pub mental: i64,
    pub ability: i64,
}

impl EssenceBonus {
    /// Soma dos bônus de uma lista de essências, pelas chaves.
    pub fn sum<'a>(keys: impl IntoIterator<Item = &'a str>) -> Self {
        let mut total = EssenceBonus::default();
        for key in keys {
            let b = essence_bonus(key);
            total.max_hp += b.max_hp;
            total.attack += b.attack;
            total.defense += b.defense;
            total.physical += b.physical;
            total.mental += b.mental;
            total.ability += b.ability;
        }
        total
    }

    /// Descrição legível, por exemplo "+3 vida máxima, +1 defesa".
    pub fn describe(&self) -> String {
        let signed = |v: i64| if v > 0 { format!("+{}", v) } else { v.to_string() };
        let mut parts = Vec::new();
        if self.max_hp != 0 {
            parts.push(format!("{} vida máxima", signed(self.max_hp)));
        }
        if self.attack != 0 {
            parts.push(format!("{} ataque", signed(self.attack)));
        }
        if self.defense != 0 {
            parts.push(format!("{} defesa", signed(self.defense)));
        }
        if self.physical != 0 {
            parts.push(format!("{} físico", signed(self.physical)));
        }
        if self.mental != 0 {
            parts.push(format!("{} mental", signed(self.mental)));
        }
        if self.ability != 0 {
            parts.push(format!("{} habilidade", signed(self.ability)));
        }
        if parts.is_empty() {
            "sem bônus".to_string()
        } else {
            parts.join(", ")
        }
    }
}

/// Ficha de RPG do personagem (espelha as colunas de mesmo nome na tabela `player`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub level: i64,
    pub xp: i64,
    pub hp: i64,
    pub max_hp: i64,
    pub attack: i64,
    pub defense: i64,
    /// Tempo de jogo acumulado, em segundos.
    pub playtime: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Stats::new()
    }
}

impl Stats {
    pub fn new() -> Self {
        Stats {
            level: 1,
            xp: 0,
            hp: 20,
            max_hp: 20,
            attack: 5,
            defense: 3,
            playtime: 0.0,
        }
    }

    /// Experiência necessária para o próximo nível.
    pub fn xp_to_next(&self) -> i64 {
        self.level * 100
    }

    /// Ganha experiência e sobe de nível quando acumula o suficiente.
    /// Devolve as mensagens de subida de nível (vazio se não subiu).
    pub fn gain_xp(&mut self, amount: i64) -> Vec<String> {
        let mut messages = Vec::new();
        self.xp += amount;
        loop {
            let needed = self.xp_to_next();
            if self.xp < needed {
                break;
            }
            self.xp -= needed;
            self.level += 1;
            self.max_hp += 5;
            self.hp = self.max_hp;
            self.attack += 1;
            self.defense += 1;
            messages.push(format!("Subiu para o nível {}!", self.level));
        }
        messages
    }
}

/// Fórmula do índice de combate geral a partir dos quatro atributos.
pub fn combat_index(physical: i64, mental: i64, ability: i64, item_level: i64) -> i64 {
    physical + mental + ability + item_level / 4
}

pub struct Player {
    pub name: String,
    /// Raça escolhida no início do jogo (decisão permanente).
    pub race: String,
    pub x: f32,
    pub y: f32,
    pub dir: Dir,
    pub frame: usize,
    pub coins: usize,
    pub stats: Stats,
    /// Soma dos atributos dos itens equipados.
    pub loadout: ItemStats,
    /// Essências equipadas (escolha permanente; só o Santo desfaz).
    pub equipped_essences: Vec<String>,
    anim: f32,
}

impl Player {
    pub fn new(tx: usize, ty: usize) -> Self {
        Player::with_race(tx, ty, "humano")
    }

    /// Cria o personagem com a ficha inicial da raça escolhida.
    pub fn with_race(tx: usize, ty: usize, race_key: &str) -> Self {
        let stats = race(race_key).map(|r| r.stats()).unwrap_or_else(Stats::new);
        Player {
            name: "Herói".to_string(),
            race: race_key.to_string(),
            x: tx as f32 * TILE,
            y: ty as f32 * TILE,
            dir: Dir::Down,
            frame: 0,
            coins: 0,
            stats,
            loadout: ItemStats::default(),
            equipped_essences: Vec::new(),
            anim: 0.0,
        }
    }

    /// Reconstrói o personagem a partir do registro salvo no banco.
    pub fn from_save(save: PlayerSave) -> Self {
        Player {
            name: save.name,
            race: save.race,
            x: save.x,
            y: save.y,
            dir: save.dir,
            frame: 0,
            coins: save.coins.max(0) as usize,
            stats: save.stats,
            loadout: ItemStats::default(),
            equipped_essences: Vec::new(),
            anim: 0.0,
        }
    }

    /// Gera o registro para salvar no banco.
    pub fn to_save(&self) -> PlayerSave {
        PlayerSave {
            name: self.name.clone(),
            race: self.race.clone(),
            x: self.x,
            y: self.y,
            dir: self.dir,
            coins: self.coins as i64,
            stats: self.stats,
        }
    }

    /// Bônus de atributos vindos da raça.
    fn race_attributes(&self) -> ItemStats {
        race(&self.race).map(|r| r.attributes).unwrap_or_default()
    }

    /// Soma dos bônus das essências equipadas.
    pub fn essence(&self) -> EssenceBonus {
        EssenceBonus::sum(self.equipped_essences.iter().map(String::as_str))
    }

    /// Vida máxima efetiva: ficha + essências.
    pub fn max_hp(&self) -> i64 {
        self.stats.max_hp + self.essence().max_hp
    }

    // Atributos exibidos na ficha: nível + itens equipados + essências + raça.

    pub fn physical(&self) -> i64 {
        self.stats.level + self.loadout.physical + self.essence().physical + self.race_attributes().physical
    }

    pub fn mental(&self) -> i64 {
        self.stats.level + self.loadout.mental + self.essence().mental + self.race_attributes().mental
    }

    pub fn ability(&self) -> i64 {
        self.stats.level + self.loadout.ability + self.essence().ability + self.race_attributes().ability
    }

    pub fn item_level(&self) -> i64 {
        self.loadout.item_level
    }

    /// Índice de combate geral: física + mental + habilidade + nível de itens / 4.
    pub fn overall(&self) -> i64 {
        combat_index(self.physical(), self.mental(), self.ability(), self.item_level())
    }

    /// Ataque usado no combate: base da ficha + física dos itens + bônus de essência.
    pub fn attack_total(&self) -> i64 {
        self.stats.attack + self.loadout.physical + self.essence().attack
    }

    /// Defesa usada no combate: base da ficha + mental dos itens + bônus de essência.
    pub fn defense_total(&self) -> i64 {
        self.stats.defense + self.loadout.mental + self.essence().defense
    }

    /// Recupera vida até o máximo efetivo e devolve quanto curou de fato.
    pub fn heal(&mut self, amount: i64) -> i64 {
        let before = self.stats.hp;
        self.stats.hp = (self.stats.hp + amount.max(0)).min(self.max_hp());
        self.stats.hp - before
    }

    /// Área de colisão (só os pés, para o corpo poder sobrepor objetos).
    pub fn rect(&self) -> Rect {
        Rect::new(self.x + COLL_X, self.y + COLL_Y, COLL_W, COLL_H)
    }

    pub fn center(&self) -> Vec2 {
        vec2(self.x + 8.0, self.y + 8.0)
    }

    /// `obstacles` são retângulos extras que bloqueiam a passagem (NPCs etc.).
    pub fn update(&mut self, dt: f32, map: &Map, obstacles: &[Rect]) {
        let mut vx: f32 = 0.0;
        let mut vy: f32 = 0.0;

        if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
            vx += 1.0;
            self.dir = Dir::Right;
        }
        if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) {
            vx -= 1.0;
            self.dir = Dir::Left;
        }
        if is_key_down(KeyCode::Down) || is_key_down(KeyCode::S) {
            vy += 1.0;
            self.dir = Dir::Down;
        }
        if is_key_down(KeyCode::Up) || is_key_down(KeyCode::W) {
            vy -= 1.0;
            self.dir = Dir::Up;
        }

        if vx == 0.0 && vy == 0.0 {
            self.frame = 0;
            self.anim = 0.0;
            return;
        }

        // Normaliza a diagonal para a velocidade ser a mesma em qualquer direção
        let len = (vx * vx + vy * vy).sqrt();
        let dx = vx / len * SPEED * dt;
        let dy = vy / len * SPEED * dt;
        self.slide(map, obstacles, dx, dy);

        self.anim += dt * 7.0;
        self.frame = (self.anim as usize) % 2;
    }

    /// Move um eixo por vez, empurrando o jogador para fora dos tiles sólidos
    /// e dos obstáculos extras (NPCs, por exemplo).
    fn slide(&mut self, map: &Map, obstacles: &[Rect], dx: f32, dy: f32) {
        if dx != 0.0 {
            self.x += dx;
            let r = self.rect();
            let y0 = (r.y / TILE).floor() as i32;
            let y1 = ((r.bottom() - 0.01) / TILE).floor() as i32;
            if dx > 0.0 {
                let tx = ((r.right() - 0.01) / TILE).floor() as i32;
                for ty in y0..=y1 {
                    if map.is_solid(tx, ty) {
                        self.x = tx as f32 * TILE - COLL_X - COLL_W;
                        break;
                    }
                }
                for ob in obstacles {
                    if hits(&self.rect(), ob) {
                        self.x = ob.x - COLL_X - COLL_W;
                    }
                }
            } else {
                let tx = (r.x / TILE).floor() as i32;
                for ty in y0..=y1 {
                    if map.is_solid(tx, ty) {
                        self.x = (tx + 1) as f32 * TILE - COLL_X;
                        break;
                    }
                }
                for ob in obstacles {
                    if hits(&self.rect(), ob) {
                        self.x = ob.right() - COLL_X;
                    }
                }
            }
        }

        if dy != 0.0 {
            self.y += dy;
            let r = self.rect();
            let x0 = (r.x / TILE).floor() as i32;
            let x1 = ((r.right() - 0.01) / TILE).floor() as i32;
            if dy > 0.0 {
                let ty = ((r.bottom() - 0.01) / TILE).floor() as i32;
                for tx in x0..=x1 {
                    if map.is_solid(tx, ty) {
                        self.y = ty as f32 * TILE - COLL_Y - COLL_H;
                        break;
                    }
                }
                for ob in obstacles {
                    if hits(&self.rect(), ob) {
                        self.y = ob.y - COLL_Y - COLL_H;
                    }
                }
            } else {
                let ty = (r.y / TILE).floor() as i32;
                for tx in x0..=x1 {
                    if map.is_solid(tx, ty) {
                        self.y = (ty + 1) as f32 * TILE - COLL_Y;
                        break;
                    }
                }
                for ob in obstacles {
                    if hits(&self.rect(), ob) {
                        self.y = ob.bottom() - COLL_Y;
                    }
                }
            }
        }
    }

    pub fn draw(&self, tex: &Textures) {
        let texture = match self.dir {
            Dir::Down => &tex.player_down[self.frame],
            Dir::Up => &tex.player_up[self.frame],
            Dir::Right => &tex.player_right[self.frame],
            Dir::Left => &tex.player_left[self.frame],
        };
        draw_texture(texture, self.x, self.y, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jogador_nao_atravessa_npc() {        let map = Map::new();
        let (px, py) = map.player_start;
        let mut player = Player::new(px, py);

        // Um "NPC" parado logo abaixo do jogador
        let npc = Rect::new(player.x + 1.0, player.y + 16.0, 14.0, 18.0);

        // Tenta andar para baixo várias vezes
        for _ in 0..50 {
            player.slide(&map, &[npc], 0.0, 2.0);
        }

        assert!(
            !hits(&player.rect(), &npc),
            "jogador acabou dentro do NPC: {:?} vs {:?}",
            player.rect(),
            npc
        );
        assert!(
            player.rect().bottom() <= npc.y + 0.01,
            "jogador passou para o outro lado: {:?}",
            player.rect()
        );
    }

    #[test]
    fn jogador_desliza_pela_lateral_do_npc() {
        let map = Map::new();
        let (px, py) = map.player_start;
        let mut player = Player::new(px, py);

        // NPC ao lado direito, com o corpo na mesma altura do jogador
        let npc = Rect::new(player.x + 13.0, player.y + 4.0, 14.0, 18.0);

        // Encosta na lateral...
        player.slide(&map, &[npc], 3.0, 0.0);
        assert!(!hits(&player.rect(), &npc));

        // ...e anda para baixo: deve deslizar, sem ser empurrado para cima
        let y_antes = player.y;
        player.slide(&map, &[npc], 0.0, 2.0);
        assert!(player.y >= y_antes, "jogador foi empurrado para cima: {}", player.y - y_antes);
        assert!(player.y <= y_antes + 2.01, "jogador andou além do esperado");
    }

    #[test]
    fn atributos_vem_do_nivel_e_dos_itens_equipados() {
        let mut player = Player::new(0, 0);
        assert_eq!(player.attack_total(), 5);
        assert_eq!(player.defense_total(), 3);
        assert_eq!(player.race, "humano");
        assert_eq!(player.overall(), 6); // nível 1 + raça +1 em cada atributo

        player.loadout = ItemStats {
            item_level: 6,
            physical: 4,
            mental: 2,
            ability: 3,
        };
        assert_eq!(player.physical(), 6); // nível 1 + 4 do item + 1 da raça
        assert_eq!(player.mental(), 4);
        assert_eq!(player.ability(), 5);
        assert_eq!(player.item_level(), 6);
        assert_eq!(player.overall(), 6 + 4 + 5 + 1);
        assert_eq!(player.attack_total(), 9);
        assert_eq!(player.defense_total(), 5);

        // Outra raça muda a ficha inicial e os atributos
        let anao = Player::with_race(0, 0, "anao");
        assert_eq!(anao.max_hp(), 28);
        assert_eq!(anao.defense_total(), 5);
        assert_eq!(anao.ability(), 0); // 1 do nível - 1 da raça

        // Mesma fórmula da referência: física + mental + habilidade + nível de itens / 4
        assert_eq!(combat_index(8, 4, 6, 8), 20);
        assert_eq!(combat_index(1, 1, 1, 3), 3); // 3 / 4 = 0 em inteiros
    }

    #[test]
    fn essencias_equipadas_dao_bonus_permanente() {
        let mut player = Player::new(0, 0);
        assert_eq!(player.max_hp(), 20);
        assert_eq!(player.essence().describe(), "sem bônus");

        player.equipped_essences.push("slime".into());
        assert_eq!(player.max_hp(), 23);
        assert_eq!(player.defense_total(), 4); // 3 + 1 da essência
        assert_eq!(player.physical(), 2); // nível + raça; a essência do slime não dá físico
        assert_eq!(player.essence().describe(), "+3 vida máxima, +1 defesa");

        // A cura respeita o máximo efetivo
        player.stats.hp = 23;
        assert_eq!(player.heal(5), 0);
        player.stats.hp = 18;
        assert_eq!(player.heal(10), 5);
        assert_eq!(player.stats.hp, 23);

        // Chaves desconhecidas não dão nada
        assert_eq!(EssenceBonus::sum(["slime", "desconhecida"]), player.essence());
    }
}
