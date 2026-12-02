//! Inimigos que vagam pelo mapa. Por enquanto, um Slime na vila.
//!
//! Encostar em um inimigo inicia um combate por turnos (`combat.rs`).

use crate::map::{Map, TILE};
use crate::player::EssenceBonus;
use crate::sprites::Textures;
use macroquad::prelude::*;
use macroquad::rand::gen_range;

/// Cartão de um tipo de inimigo: estatísticas e recompensas.
pub struct EnemyKind {
    pub key: &'static str,
    pub name: &'static str,
    /// Nível do monstro: quanto maior, menor a chance de deixar essência.
    pub level: i64,
    pub max_hp: i64,
    pub attack: i64,
    pub defense: i64,
    pub xp: i64,
    pub coins: i64,
    /// Essência que pode deixar ao ser derrotado: (chave no banco, nome para exibir).
    pub essence: &'static str,
    pub essence_name: &'static str,
}

pub const SLIME: EnemyKind = EnemyKind {
    key: "slime",
    name: "Slime",
    level: 1,
    max_hp: 12,
    attack: 3,
    defense: 1,
    xp: 15,
    coins: 2,
    essence: "slime",
    essence_name: "Slime",
};

const SPEED: f32 = 16.0; // pixels por segundo
const RADIUS: f32 = 24.0; // até onde se afasta do ponto inicial
/// Segundos até reaparecer depois de derrotado.
pub const RESPAWN: f32 = 45.0;
/// Segundos sem poder iniciar combate logo após uma fuga ou derrota.
pub const COOLDOWN: f32 = 3.0;

/// Todos os tipos de inimigo do jogo.
pub const ENEMIES: &[EnemyKind] = &[SLIME];

/// Rank de uma essência conforme a quantidade coletada (sobe a cada 3).
pub fn essence_rank(count: i64) -> i64 {
    1 + (count.max(1) - 1) / 3
}

/// Chance de um monstro deixar sua essência ao ser derrotado.
///
/// Regra de projeto: a taxa deve ser extremamente baixa e cair com o nível.
/// Começa em 5% no nível 1 e cai pela metade a cada nível
/// (nível 2: 2,5%; nível 3: 1,25%; nível 4: 0,625%; nível 5: 0,3125%).
pub fn essence_drop_chance(level: i64) -> f32 {
    0.05 * 0.5_f32.powi((level.max(1) - 1) as i32)
}

/// Sorteio do drop de essência. `roll` deve ser um número entre 0 e 999_999.
pub fn essence_drops(level: i64, roll: u32) -> bool {
    let threshold = (essence_drop_chance(level) * 1_000_000.0) as u32;
    roll < threshold
}

/// Chance formatada para exibir (por exemplo "5%" ou "0.3125%").
pub fn essence_drop_label(level: i64) -> String {
    format!("{}%", essence_drop_chance(level) * 100.0)
}

/// Um tipo de essência: o que ela dá a quem a equipa.
pub struct EssenceDef {
    pub key: &'static str,
    pub name: &'static str,
    pub bonus: EssenceBonus,
}

/// Catálogo de essências. Cada uma dá um bônus diferente.
pub const ESSENCES: &[EssenceDef] = &[EssenceDef {
    key: "slime",
    name: "Essência do Slime",
    bonus: EssenceBonus {
        max_hp: 3,
        attack: 0,
        defense: 1,
        physical: 0,
        mental: 0,
        ability: 0,
    },
}];

/// Bônus que uma essência dá, pela chave.
pub fn essence_bonus(key: &str) -> EssenceBonus {
    ESSENCES
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.bonus)
        .unwrap_or_default()
}

/// Nome de exibição de uma essência, pela chave.
pub fn essence_title(key: &str) -> &'static str {
    ESSENCES
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.name)
        .unwrap_or("Essência desconhecida")
}

/// Nome de exibição de uma essência, pelo identificador guardado no banco.
pub fn essence_name(key: &str) -> &'static str {
    ENEMIES
        .iter()
        .find(|kind| kind.essence == key)
        .map(|kind| kind.essence_name)
        .unwrap_or("Desconhecida")
}

pub struct Enemy {
    pub kind: &'static EnemyKind,
    pub x: f32,
    pub y: f32,
    home_x: f32,
    home_y: f32,
    pub alive: bool,
    /// Está em combate (não é desenhado nem atualizado no mapa).
    pub engaged: bool,
    /// Segundos restantes sem poder iniciar um combate.
    pub cooldown: f32,
    respawn: f32,
    vx: f32,
    vy: f32,
    dir_timer: f32,
    anim: f32,
}

impl Enemy {
    pub fn slime(tx: usize, ty: usize) -> Self {
        Enemy::new(&SLIME, tx, ty)
    }

    pub fn new(kind: &'static EnemyKind, tx: usize, ty: usize) -> Self {
        let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
        Enemy {
            kind,
            x,
            y,
            home_x: x,
            home_y: y,
            alive: true,
            engaged: false,
            cooldown: 0.0,
            respawn: 0.0,
            vx: 0.0,
            vy: 0.0,
            dir_timer: 0.0,
            anim: 0.0,
        }
    }

    /// Área de contato (parte de baixo do sprite).
    pub fn rect(&self) -> Rect {
        Rect::new(self.x + 2.0, self.y + 8.0, 12.0, 8.0)
    }

    /// Derrotado: some do mapa e volta depois de um tempo.
    pub fn defeat(&mut self) {
        self.alive = false;
        self.engaged = false;
        self.respawn = RESPAWN;
    }

    /// O combate terminou sem vitória: continua no mapa, mas não inicia
    /// outro combate por alguns segundos.
    pub fn release(&mut self) {
        self.engaged = false;
        self.cooldown = COOLDOWN;
    }

    pub fn update(&mut self, dt: f32, map: &Map) {
        if !self.alive {
            self.respawn -= dt;
            if self.respawn <= 0.0 {
                self.alive = true;
                self.x = self.home_x;
                self.y = self.home_y;
                self.vx = 0.0;
                self.vy = 0.0;
                self.cooldown = 1.0;
            }
            return;
        }
        if self.cooldown > 0.0 {
            self.cooldown -= dt;
        }
        if self.engaged {
            return;
        }
        self.anim += dt;

        // Muda de ideia de vez em quando: andar em uma direção ou parar
        self.dir_timer -= dt;
        if self.dir_timer <= 0.0 {
            self.dir_timer = gen_range(0.8, 2.2);
            const DIRS: [(f32, f32); 4] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
            let choice = gen_range(0, 5);
            if choice == 0 {
                self.vx = 0.0;
                self.vy = 0.0;
            } else {
                let d = DIRS[(choice - 1) as usize];
                self.vx = d.0 * SPEED;
                self.vy = d.1 * SPEED;
            }
        }
        if self.vx == 0.0 && self.vy == 0.0 {
            return;
        }

        // Longe demais de casa? Volta para o ponto inicial.
        let (dx, dy) = (self.home_x - self.x, self.home_y - self.y);
        let dist2 = dx * dx + dy * dy;
        if dist2 > RADIUS * RADIUS {
            let len = dist2.sqrt();
            self.vx = dx / len * SPEED;
            self.vy = dy / len * SPEED;
        }

        let (nx, ny) = (self.x + self.vx * dt, self.y + self.vy * dt);
        if !self.blocked(nx, self.y, map) {
            self.x = nx;
        } else {
            self.vx = 0.0;
        }
        if !self.blocked(self.x, ny, map) {
            self.y = ny;
        } else {
            self.vy = 0.0;
        }
    }

    /// A área de contato colocada em (x, y) bate em algum tile sólido?
    fn blocked(&self, x: f32, y: f32, map: &Map) -> bool {
        let r = Rect::new(x + 2.0, y + 8.0, 12.0, 8.0);
        let corners = [
            (r.x, r.y),
            (r.right() - 0.01, r.y),
            (r.x, r.bottom() - 0.01),
            (r.right() - 0.01, r.bottom() - 0.01),
        ];
        for (px, py) in corners {
            if map.is_solid((px / TILE).floor() as i32, (py / TILE).floor() as i32) {
                return true;
            }
        }
        false
    }

    pub fn frame(&self) -> usize {
        ((self.anim * 5.0) as usize) % 2
    }

    pub fn draw(&self, tex: &Textures) {
        draw_texture(&tex.slime[self.frame()], self.x, self.y, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::rand::srand;

    #[test]
    fn slime_vaga_sem_entrar_em_tiles_solidos_e_sem_se_afastar() {
        let map = Map::new();
        let mut slime = Enemy::slime(30, 16);
        let (home_x, home_y) = (slime.x, slime.y);

        for _ in 0..800 {
            slime.update(0.05, &map);
            let r = slime.rect();
            for (px, py) in [
                (r.x, r.y),
                (r.right() - 0.01, r.y),
                (r.x, r.bottom() - 0.01),
                (r.right() - 0.01, r.bottom() - 0.01),
            ] {
                assert!(
                    !map.is_solid((px / TILE) as i32, (py / TILE) as i32),
                    "slime entrou em um tile sólido em ({:.1}, {:.1})",
                    slime.x,
                    slime.y
                );
            }
            let (dx, dy) = (slime.x - home_x, slime.y - home_y);
            assert!(
                dx * dx + dy * dy <= (RADIUS + 1.0) * (RADIUS + 1.0),
                "slime se afastou demais de casa"
            );
        }
    }

    #[test]
    fn derrota_e_reaparecimento() {
        let map = Map::new();
        let mut slime = Enemy::slime(30, 16);
        slime.defeat();
        assert!(!slime.alive);

        for _ in 0..((RESPAWN / 0.05) as usize + 2) {
            slime.update(0.05, &map);
        }
        assert!(slime.alive);
        assert!(slime.cooldown > 0.0);
    }

    #[test]
    fn essencia_e_rara_e_mais_rara_em_monstros_fortes() {
        // Nível 1: 5% -> 50_000 em 1_000_000 sorteios possíveis
        assert!((essence_drop_chance(1) - 0.05).abs() < 1e-6);
        assert!(essence_drops(1, 0));
        assert!(essence_drops(1, 49_999));
        assert!(!essence_drops(1, 50_000));
        assert!(!essence_drops(1, 999_999));

        // Cai pela metade a cada nível
        assert!((essence_drop_chance(2) - 0.025).abs() < 1e-6);
        assert!(!essence_drops(2, 25_000));
        assert!((essence_drop_chance(3) - 0.0125).abs() < 1e-6);
        assert!((essence_drop_chance(5) - 0.003_125).abs() < 1e-6);
        assert!((essence_drop_chance(10) - 0.000_097_656_25).abs() < 1e-9);

        // Nível inválido não vira chance maior que a do nível 1
        assert!((essence_drop_chance(0) - 0.05).abs() < 1e-6);

        assert_eq!(essence_drop_label(1), "5%");
        assert_eq!(essence_drop_label(2), "2.5%");
        assert_eq!(essence_drop_label(4), "0.625%");
    }

    #[test]
    fn sorteio_do_drop_respeita_a_chance() {
        srand(42);
        let rolls = 20_000;
        let drops = (0..rolls)
            .filter(|_| essence_drops(1, gen_range(0, 1_000_000) as u32))
            .count();
        // 5% esperado; aceita entre 3,5% e 6,5%
        assert!(
            (700..=1300).contains(&drops),
            "fora do esperado para 5%: {} em {}",
            drops,
            rolls
        );

        // Nível 5 (0,3125%): ~62 em 20 mil
        let drops = (0..rolls)
            .filter(|_| essence_drops(5, gen_range(0, 1_000_000) as u32))
            .count();
        assert!((30..=100).contains(&drops), "nível 5 fora do esperado: {}", drops);
    }
}
