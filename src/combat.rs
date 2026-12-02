//! Combate por turnos: o herói contra um inimigo, com animação de ataque.
//!
//! Cada turno é conduzido por um pequeno roteiro de passos (`Step`): investida,
//! golpe, mensagem, espera e fim. Enquanto o roteiro roda o menu fica oculto;
//! quando ele termina, é a vez do jogador escolher uma ação.

use crate::db::{Db, ItemStack};
use crate::enemy::{
    essence_drops, essence_drop_label, essence_name, essence_rank, essence_title, EnemyKind,
};
use crate::player::Player;
use crate::sprites::Textures;
use crate::ui::{
    bar, draw_text_bottom_centered, draw_text_centered, draw_text_top, panel, wrap_text, GREY,
    YELLOW,
};
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Player,
    Enemy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Victory,
    Fled,
    Defeat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Actions,
    Items,
}

/// Um passo do roteiro do turno.
#[derive(Clone, Debug)]
enum Step {
    /// Quem avança em direção ao adversário e volta.
    Lunge { who: Side, dur: f32 },
    /// Golpe recebido por `who` (aplica o dano e os efeitos visuais).
    Hit { who: Side, dmg: i64 },
    Message(String),
    Wait(f32),
    End(Outcome),
}

impl Step {
    fn duration(&self) -> f32 {
        match self {
            Step::Lunge { dur, .. } => *dur,
            Step::Hit { .. } => 0.25,
            Step::Message(_) => 0.45,
            Step::Wait(d) => *d,
            Step::End(_) => 0.0,
        }
    }
}

struct DamageNumber {
    side: Side,
    text: String,
    t: f32,
}

struct Slash {
    side: Side,
    t: f32,
}

pub const ACTIONS: &[&str] = &["Atacar", "Item", "Fugir"];
const LOG_LINES: usize = 3;
const SPRITE: f32 = 80.0; // tamanho dos sprites na arena (5x)
const NUMBER_LIFE: f32 = 0.9;
const SLASH_LIFE: f32 = 0.25;

pub struct Battle {
    pub kind: &'static EnemyKind,
    pub enemy_hp: i64,
    pub menu: Menu,
    pub selected: usize,
    pub items: Vec<ItemStack>,
    pub log: Vec<String>,
    pub result: Option<Outcome>,
    /// Linhas mostradas no painel de resultado (recompensas etc.).
    pub summary: Vec<String>,
    /// Essência que dropou e ainda não foi decidida (equipar ou guardar).
    pub prompt_key: Option<String>,
    /// Resultado da decisão sobre a essência, mostrado no painel de vitória.
    pub prompt_status: Option<String>,
    script: VecDeque<Step>,
    current: Option<Step>,
    step_t: f32,
    time: f32,
    player_off: Vec2,
    enemy_off: Vec2,
    player_flash: f32,
    enemy_flash: f32,
    shake: f32,
    numbers: Vec<DamageNumber>,
    slashes: Vec<Slash>,
}

/// Dano de um golpe: ataque menos defesa, com uma margem aleatória, nunca menos que 1.
pub fn compute_damage(attack: i64, defense: i64, roll: i64) -> i64 {
    (attack - defense + roll).max(1)
}

/// Interpreta o efeito de um item no formato `heal:10`.
pub fn heal_amount(effect: Option<&str>) -> Option<i64> {
    let effect = effect?;
    let (kind, value) = effect.split_once(':')?;
    if kind != "heal" {
        return None;
    }
    value.parse().ok()
}

/// Desenha uma textura ampliada, mantendo os pixels nítidos.
fn draw_big(texture: &Texture2D, x: f32, y: f32, color: Color) {
    draw_texture_ex(
        texture,
        x,
        y,
        color,
        DrawTextureParams {
            dest_size: Some(vec2(SPRITE, SPRITE)),
            ..Default::default()
        },
    );
}

impl Battle {
    pub fn new(kind: &'static EnemyKind) -> Self {
        let mut battle = Battle {
            kind,
            enemy_hp: kind.max_hp,
            menu: Menu::Actions,
            selected: 0,
            items: Vec::new(),
            log: vec![format!("Um {} selvagem apareceu!", kind.name)],
            result: None,
            summary: Vec::new(),
            prompt_key: None,
            prompt_status: None,
            script: VecDeque::new(),
            current: None,
            step_t: 0.0,
            time: 0.0,
            player_off: Vec2::ZERO,
            enemy_off: Vec2::ZERO,
            player_flash: 0.0,
            enemy_flash: 0.0,
            shake: 0.0,
            numbers: Vec::new(),
            slashes: Vec::new(),
        };
        battle.script.push_back(Step::Wait(0.6));
        battle
    }

    /// Há uma animação em andamento (o menu fica oculto).
    pub fn is_busy(&self) -> bool {
        self.current.is_some() || !self.script.is_empty()
    }

    pub fn menu_len(&self) -> usize {
        match self.menu {
            Menu::Actions => ACTIONS.len(),
            Menu::Items => self.items.len() + 1, // + "Voltar"
        }
    }

    pub fn move_selection(&mut self, up: bool, down: bool) {
        let len = self.menu_len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        if down {
            self.selected = (self.selected + 1) % len;
        }
        if up {
            self.selected = (self.selected + len - 1) % len;
        }
    }

    /// Volta do submenu de itens para as ações.
    pub fn back(&mut self) {
        if self.menu == Menu::Items {
            self.menu = Menu::Actions;
            self.selected = 1;
        }
    }

    /// Executa a opção selecionada do menu.
    pub fn choose(&mut self, player: &mut Player, db: &mut Db) {
        match self.menu {
            Menu::Actions => match self.selected {
                0 => self.player_attack(player, db),
                1 => {
                    self.items = db
                        .load_inventory()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|item| item.kind == "consumable")
                        .collect();
                    if self.items.is_empty() {
                        self.push_log("Não há itens para usar.".to_string());
                    } else {
                        self.menu = Menu::Items;
                        self.selected = 0;
                    }
                }
                _ => self.try_flee(player),
            },
            Menu::Items => {
                if self.selected >= self.items.len() {
                    self.back();
                    return;
                }
                let item = self.items[self.selected].clone();
                if player.stats.hp >= player.max_hp() {
                    self.push_log("A vida já está cheia.".to_string());
                    return;
                }
                let heal = heal_amount(item.effect.as_deref()).unwrap_or(0);
                let gained = player.heal(heal);
                if let Err(e) = db.take_item(&item.key) {
                    eprintln!("erro ao remover o item: {}", e);
                }
                self.push_log(format!("Herói usou {}. +{} de vida.", item.name, gained));
                self.menu = Menu::Actions;
                self.selected = 1;
                let steps = self.enemy_turn(player);
                self.start_script(steps, player);
            }
        }
    }

    fn player_attack(&mut self, player: &mut Player, db: &mut Db) {
        let dmg = compute_damage(player.attack_total(), self.kind.defense, gen_range(0, 4));
        let mut steps = vec![
            Step::Lunge {
                who: Side::Player,
                dur: 0.4,
            },
            Step::Hit {
                who: Side::Enemy,
                dmg,
            },
            Step::Wait(0.3),
        ];
        if self.enemy_hp - dmg <= 0 {
            let roll = gen_range(0, 1_000_000) as u32;
            steps.extend(self.victory(player, db, roll));
        } else {
            steps.extend(self.enemy_turn(player));
        }
        self.start_script(steps, player);
    }

    /// Turno do inimigo: espera, avança, golpeia e espera. Se o herói cair,
    /// encerra o combate com derrota.
    fn enemy_turn(&self, player: &Player) -> Vec<Step> {
        let dmg = compute_damage(self.kind.attack, player.defense_total(), gen_range(0, 3));
        let mut steps = vec![
            Step::Wait(0.3),
            Step::Lunge {
                who: Side::Enemy,
                dur: 0.4,
            },
            Step::Hit {
                who: Side::Player,
                dmg,
            },
            Step::Wait(0.3),
        ];
        if player.stats.hp - dmg <= 0 {
            steps.push(Step::Message("Herói caiu em combate...".to_string()));
            steps.push(Step::End(Outcome::Defeat));
        }
        steps
    }

    /// Vitória: aplica as recompensas e prepara as mensagens. `roll` decide a
    /// essência (rara: 5% no nível 1, caindo pela metade a cada nível).
    fn victory(&mut self, player: &mut Player, db: &mut Db, roll: u32) -> Vec<Step> {
        let mut steps = vec![Step::Message(format!("{} foi derrotado!", self.kind.name))];

        let levels = player.stats.gain_xp(self.kind.xp);
        if !levels.is_empty() {
            // Subiu de nível: vida cheia até o máximo efetivo (com essências)
            player.stats.hp = player.max_hp();
        }
        player.coins += self.kind.coins as usize;

        let mut lines = vec![
            format!("+{} XP", self.kind.xp),
            format!("+{} moedas", self.kind.coins),
        ];
        lines.extend(levels);
        if essence_drops(self.kind.level, roll) {
            if let Ok(count) = db.give_essence(self.kind.essence) {
                // A decisão de equipar (permanente) é do jogador, depois do resultado
                self.prompt_key = Some(self.kind.essence.to_string());
                lines.push(format!(
                    "Essência obtida: {} - Rank {}",
                    self.kind.essence_name,
                    essence_rank(count)
                ));
            }
        }
        let owned: Vec<String> = db
            .load_essences()
            .unwrap_or_default()
            .iter()
            .map(|(key, count)| format!("{} x{}", essence_name(key), count))
            .collect();
        if !owned.is_empty() {
            lines.push(format!("Coleção: {}", owned.join(", ")));
        }
        for line in lines {
            self.summary.push(line.clone());
            steps.push(Step::Message(line));
        }
        steps.push(Step::End(Outcome::Victory));
        steps
    }

    fn try_flee(&mut self, player: &mut Player) {
        if gen_range(0, 100) < 70 {
            self.push_log("Herói fugiu em segurança!".to_string());
            self.summary.push("Você voltou em segurança.".to_string());
            self.start_script(vec![Step::Wait(0.3), Step::End(Outcome::Fled)], player);
        } else {
            self.push_log("Herói tentou fugir, mas falhou!".to_string());
            let steps = self.enemy_turn(player);
            self.start_script(steps, player);
        }
    }

    fn start_script(&mut self, steps: Vec<Step>, player: &mut Player) {
        self.script = steps.into();
        self.current = None;
        self.step_t = 0.0;
        self.next_step(player);
    }

    fn next_step(&mut self, player: &mut Player) {
        self.current = self.script.pop_front();
        self.step_t = 0.0;
        if let Some(step) = self.current.clone() {
            self.on_start(step, player);
        }
    }

    fn on_start(&mut self, step: Step, player: &mut Player) {
        match step {
            Step::Hit { who, dmg } => self.apply_hit(who, dmg, player),
            Step::Message(text) => self.push_log(text),
            Step::End(outcome) => self.result = Some(outcome),
            _ => {}
        }
    }

    fn apply_hit(&mut self, who: Side, dmg: i64, player: &mut Player) {
        match who {
            Side::Enemy => {
                self.enemy_hp = (self.enemy_hp - dmg).max(0);
                self.enemy_flash = 1.0;
                self.shake = 1.0;
                self.numbers.push(DamageNumber {
                    side: Side::Enemy,
                    text: dmg.to_string(),
                    t: 0.0,
                });
                self.slashes.push(Slash {
                    side: Side::Enemy,
                    t: 0.0,
                });
                self.push_log(format!("Herói causou {} de dano.", dmg));
            }
            Side::Player => {
                player.stats.hp = (player.stats.hp - dmg).max(0);
                self.player_flash = 1.0;
                self.shake = 0.7;
                self.numbers.push(DamageNumber {
                    side: Side::Player,
                    text: dmg.to_string(),
                    t: 0.0,
                });
                self.slashes.push(Slash {
                    side: Side::Player,
                    t: 0.0,
                });
                self.push_log(format!("{} causou {} de dano.", self.kind.name, dmg));
            }
        }
    }

    fn push_log(&mut self, text: String) {
        self.log.push(text);
        let len = self.log.len();
        if len > 8 {
            self.log.drain(..len - 8);
        }
    }

    pub fn update(&mut self, dt: f32, player: &mut Player) {
        self.time += dt;
        self.player_flash = (self.player_flash - dt * 4.0).max(0.0);
        self.enemy_flash = (self.enemy_flash - dt * 4.0).max(0.0);
        self.shake = (self.shake - dt * 5.0).max(0.0);
        for n in &mut self.numbers {
            n.t += dt;
        }
        self.numbers.retain(|n| n.t < NUMBER_LIFE);
        for s in &mut self.slashes {
            s.t += dt;
        }
        self.slashes.retain(|s| s.t < SLASH_LIFE);

        self.player_off = Vec2::ZERO;
        self.enemy_off = Vec2::ZERO;

        // Primeiro passo de um roteiro recém-enfileirado
        if self.current.is_none() && !self.script.is_empty() {
            self.next_step(player);
        }

        if let Some(step) = self.current.clone() {
            self.step_t += dt;
            if let Step::Lunge { who, dur } = step {
                // Vai até o alvo nos primeiros 45% do tempo e volta no resto.
                let p = (self.step_t / dur).min(1.0);
                let k = if p < 0.45 {
                    p / 0.45
                } else {
                    1.0 - (p - 0.45) / 0.55
                };
                let d = k * 90.0;
                match who {
                    Side::Player => self.player_off = vec2(d, 0.0),
                    Side::Enemy => self.enemy_off = vec2(-d, 0.0),
                }
            }
            if self.step_t >= step.duration() {
                self.next_step(player);
            }
        }
    }

    fn enemy_frame(&self) -> usize {
        ((self.time * 5.0) as usize) % 2
    }

    // ------------------------------------------------------------------
    // Desenho
    // ------------------------------------------------------------------

    pub fn draw(&self, tex: &Textures, player: &Player) {
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.6));
        panel(20.0, 20.0, sw - 40.0, sh - 40.0);

        // Arena: herói à esquerda, inimigo à direita, sobre um chão com sombra
        let ground_y = sh * 0.56;
        let shake = if self.shake > 0.0 {
            vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)) * self.shake * 5.0
        } else {
            vec2(0.0, 0.0)
        };
        let player_pos = vec2(sw * 0.30 - SPRITE / 2.0, ground_y - SPRITE) + self.player_off + shake;
        let enemy_pos = vec2(sw * 0.70 - SPRITE / 2.0, ground_y - SPRITE) + self.enemy_off + shake;

        for pos in [player_pos, enemy_pos] {
            draw_texture_ex(
                &tex.shadow,
                pos.x + SPRITE / 2.0 - 60.0,
                ground_y - 20.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(120.0, 40.0)),
                    ..Default::default()
                },
            );
        }

        let bob = (self.time * 3.0).sin() * 2.0;
        let flash = Color::new(1.0, 0.35, 0.35, 1.0);
        let player_color = if self.player_flash > 0.4 { flash } else { WHITE };
        let enemy_color = if self.enemy_flash > 0.4 { flash } else { WHITE };
        draw_big(&tex.player_right[0], player_pos.x, player_pos.y + bob, player_color);
        draw_big(&tex.slime[self.enemy_frame()], enemy_pos.x, enemy_pos.y - bob, enemy_color);

        // Cortes do golpe (um "X" que apaga rápido)
        for s in &self.slashes {
            let base = (if s.side == Side::Enemy { enemy_pos } else { player_pos })
                + vec2(SPRITE / 2.0, SPRITE / 2.0);
            let a = 1.0 - s.t / SLASH_LIFE;
            draw_line(
                base.x - 26.0,
                base.y - 26.0,
                base.x + 26.0,
                base.y + 26.0,
                4.0 * a + 1.0,
                Color::new(1.0, 1.0, 1.0, a),
            );
            draw_line(
                base.x + 26.0,
                base.y - 26.0,
                base.x - 26.0,
                base.y + 26.0,
                3.0 * a + 1.0,
                Color::new(1.0, 1.0, 0.6, a * 0.8),
            );
        }

        // Números de dano subindo
        for n in &self.numbers {
            let base = (if n.side == Side::Enemy { enemy_pos } else { player_pos })
                + vec2(SPRITE / 2.0, 16.0);
            let a = 1.0 - n.t / NUMBER_LIFE;
            draw_text_centered(
                &n.text,
                base.x - 80.0,
                160.0,
                base.y - n.t * 45.0,
                30.0,
                Color::new(1.0, 0.92, 0.35, a),
            );
        }

        // Nome e vida de cada lado
        self.header(
            sw * 0.30,
            "Herói",
            format!("Nv {}", player.stats.level),
            player.stats.hp,
            player.max_hp(),
        );
        self.header(
            sw * 0.70,
            self.kind.name,
            format!(
                "Nv {} · essência {}",
                self.kind.level,
                essence_drop_label(self.kind.level)
            ),
            self.enemy_hp,
            self.kind.max_hp,
        );

        // Menu de ações (esquerda) e registro do combate (direita)
        let menu_w = 280.0;
        let gap = 16.0;
        let bottom_y = sh - 200.0;
        let log_x = 40.0 + menu_w + gap;
        let log_w = sw - 40.0 - menu_w - gap - 40.0;
        panel(40.0, bottom_y, menu_w, 160.0);
        panel(log_x, bottom_y, log_w, 160.0);

        if !self.is_busy() && self.result.is_none() {
            let rows: Vec<String> = match self.menu {
                Menu::Actions => ACTIONS.iter().map(|s| s.to_string()).collect(),
                Menu::Items => {
                    let mut rows: Vec<String> = self
                        .items
                        .iter()
                        .map(|item| format!("{}  x{}", item.name, item.quantity))
                        .collect();
                    rows.push("Voltar".to_string());
                    rows
                }
            };
            for (i, row) in rows.iter().enumerate() {
                self.option_row(56.0, bottom_y + 16.0 + i as f32 * 40.0, menu_w - 32.0, row, i == self.selected);
            }
        }
        draw_text_top(
            &format!("Moedas: {}", player.coins),
            56.0,
            bottom_y + 136.0,
            14.0,
            Color::new(0.78, 0.78, 0.85, 1.0),
        );

        // Últimas linhas do registro, a mais recente embaixo
        for (i, line) in self.log.iter().rev().take(LOG_LINES).enumerate() {
            let color = if i == 0 { WHITE } else { Color::new(0.78, 0.78, 0.85, 1.0) };
            draw_text_top(line, log_x + 16.0, bottom_y + 124.0 - i as f32 * 26.0, 16.0, color);
        }

        // Painel de resultado
        if let Some(outcome) = self.result {
            let (w, h) = (560.0_f32.min(sw - 40.0), 240.0_f32.min(sh - 40.0));
            let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
            panel(x, y, w, h);
            let title = match outcome {
                Outcome::Victory => "VITÓRIA",
                Outcome::Fled => "FUGA",
                Outcome::Defeat => "DERROTA",
            };
            let color = match outcome {
                Outcome::Victory => Color::new(0.95, 0.79, 0.30, 1.0),
                Outcome::Defeat => Color::new(0.91, 0.36, 0.36, 1.0),
                _ => WHITE,
            };
            draw_text_centered(title, x, w, y + 18.0, 28.0, color);
            if outcome == Outcome::Defeat {
                draw_text_centered(
                    "Você acorda na vila com a vida restaurada.",
                    x,
                    w,
                    y + 66.0,
                    18.0,
                    WHITE,
                );
            }
            let mut line_y = y + 58.0;
            for line in &self.summary {
                draw_text_centered(line, x, w, line_y, 17.0, WHITE);
                line_y += 24.0;
            }
            if let Some(status) = &self.prompt_status {
                let mut wy = y + h - 70.0;
                for line in wrap_text(status, w - 48.0, 15.0) {
                    draw_text_top(&line, x + 24.0, wy, 15.0, GREEN);
                    wy += 20.0;
                }
            }
            draw_text_bottom_centered("Enter: continuar", x, w, y + h - 12.0, 14.0, GREY);
        }

        // Pergunta sobre a essência que dropou: equipar é uma escolha permanente
        if let Some(key) = &self.prompt_key {
            let (w, h) = (640.0_f32.min(sw - 40.0), 230.0_f32.min(sh - 40.0));
            let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
            panel(x, y, w, h);
            draw_text_centered("Essência obtida!", x, w, y + 16.0, 24.0, YELLOW);
            draw_text_centered(essence_title(key), x, w, y + 50.0, 20.0, WHITE);
            // O efeito só é revelado quando o jogador equipa: a escolha é às cegas.
            draw_text_centered(
                "Seu efeito só se revela quando equipada.",
                x,
                w,
                y + 80.0,
                16.0,
                GREY,
            );
            let warning = "Equipar é para sempre: só um Santo remove uma essência, e cobra caro por isso.";
            let mut wy = y + 110.0;
            for line in wrap_text(warning, w - 48.0, 15.0) {
                draw_text_top(&line, x + 24.0, wy, 15.0, GREY);
                wy += 20.0;
            }
            draw_text_bottom_centered(
                "Enter: equipar      Esc: guardar na coleção",
                x,
                w,
                y + h - 14.0,
                15.0,
                YELLOW,
            );
        }
    }

    fn header(&self, cx: f32, name: &str, subtitle: String, hp: i64, max_hp: i64) {
        draw_text_centered(name, cx - 150.0, 300.0, 58.0, 20.0, WHITE);
        if !subtitle.is_empty() {
            draw_text_centered(&subtitle, cx - 150.0, 300.0, 84.0, 14.0, Color::new(0.78, 0.78, 0.85, 1.0));
        }
        bar(
            cx - 110.0,
            110.0,
            220.0,
            14.0,
            hp as f32,
            max_hp as f32,
            Color::new(0.91, 0.36, 0.36, 1.0),
        );
        draw_text_centered(
            &format!("HP  {} / {}", hp, max_hp),
            cx - 150.0,
            300.0,
            130.0,
            14.0,
            Color::new(0.78, 0.78, 0.85, 1.0),
        );
    }

    fn option_row(&self, x: f32, y: f32, w: f32, text: &str, selected: bool) {
        if selected {
            draw_rectangle(x - 8.0, y - 6.0, w, 36.0, Color::new(1.0, 1.0, 1.0, 0.12));
            draw_text_top(">", x, y, 20.0, Color::new(0.95, 0.79, 0.30, 1.0));
        }
        draw_text_top(text, x + 20.0, y, 20.0, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::SLIME;
    use crate::player::Stats;
    use macroquad::rand::srand;

    /// Roda o roteiro até o menu voltar ou o combate terminar.
    fn run_until_ready(battle: &mut Battle, player: &mut Player) {
        let mut guard = 0;
        while battle.is_busy() && battle.result.is_none() {
            battle.update(0.05, player);
            guard += 1;
            assert!(guard < 2000, "o roteiro do combate não terminou");
        }
    }

    #[test]
    fn dano_nunca_e_menor_que_um() {
        assert_eq!(compute_damage(3, 10, 0), 1);
        assert_eq!(compute_damage(5, 1, 0), 4);
        assert_eq!(compute_damage(5, 1, 3), 7);
    }

    #[test]
    fn interpreta_efeitos_de_item() {
        assert_eq!(heal_amount(Some("heal:10")), Some(10));
        assert_eq!(heal_amount(Some("burn:10")), None);
        assert_eq!(heal_amount(None), None);
        assert_eq!(essence_rank(1), 1);
        assert_eq!(essence_rank(3), 1);
        assert_eq!(essence_rank(4), 2);
        assert_eq!(essence_rank(7), 3);
    }

    #[test]
    fn vitoria_entrega_recompensas() {
        srand(7);
        let mut db = Db::open(":memory:").unwrap();
        let mut player = Player::new(0, 0);
        player.stats.attack = 50; // um golpe basta
        db.save_player(&player.to_save()).unwrap();

        let mut battle = Battle::new(&SLIME);
        run_until_ready(&mut battle, &mut player);
        assert!(!battle.is_busy());
        assert_eq!(battle.result, None);

        battle.choose(&mut player, &mut db); // Atacar
        run_until_ready(&mut battle, &mut player);

        assert_eq!(battle.result, Some(Outcome::Victory));
        assert_eq!(battle.enemy_hp, 0);
        assert_eq!(player.stats.xp, SLIME.xp);
        assert_eq!(player.coins, SLIME.coins as usize);
        // A essência só entra (e só é oferecida) quando o sorteio (raro) acontece
        let dropped = battle.summary.iter().any(|line| line.contains("Essência"));
        assert_eq!(battle.prompt_key.is_some(), dropped);
        assert_eq!(!db.load_essences().unwrap().is_empty(), dropped);
        // Vitória não equipa nada sozinha: a escolha é do jogador
        assert!(db.load_equipped_essences().unwrap().is_empty());
    }

    #[test]
    fn essencia_so_entrega_quando_o_sorteio_diz() {
        let mut db = Db::open(":memory:").unwrap();
        let mut player = Player::new(0, 0);
        db.save_player(&player.to_save()).unwrap();

        // Sorteio máximo: nunca dropa
        let mut battle = Battle::new(&SLIME);
        battle.victory(&mut player, &mut db, 999_999);
        assert!(!battle.summary.iter().any(|l| l.contains("Essência")));
        assert_eq!(battle.prompt_key, None);
        assert!(db.load_essences().unwrap().is_empty());

        // Sorteio mínimo: sempre dropa e fica aguardando a decisão do jogador
        let mut battle = Battle::new(&SLIME);
        battle.victory(&mut player, &mut db, 0);
        assert!(battle.summary.iter().any(|l| l.contains("Essência obtida: Slime - Rank 1")));
        assert_eq!(battle.prompt_key.as_deref(), Some("slime"));
        assert_eq!(db.load_essences().unwrap(), vec![("slime".to_string(), 1)]);
    }

    #[test]
    fn derrota_encerra_o_combate() {
        srand(11);
        let mut db = Db::open(":memory:").unwrap();
        let mut player = Player::new(0, 0);
        player.stats.hp = 1;
        player.stats.defense = 0;
        player.stats.attack = 1; // não mata o slime
        db.save_player(&player.to_save()).unwrap();

        let mut battle = Battle::new(&SLIME);
        run_until_ready(&mut battle, &mut player);
        battle.choose(&mut player, &mut db); // Atacar
        run_until_ready(&mut battle, &mut player);

        assert_eq!(battle.result, Some(Outcome::Defeat));
        assert_eq!(player.stats.hp, 0);
    }

    #[test]
    fn xp_sobe_de_nivel() {
        let mut stats = Stats::new();
        assert!(stats.gain_xp(99).is_empty());
        let msgs = stats.gain_xp(1);
        assert_eq!(stats.level, 2);
        assert_eq!(stats.xp, 0);
        assert_eq!(stats.max_hp, 25);
        assert_eq!(stats.hp, 25);
        assert_eq!(msgs, vec!["Subiu para o nível 2!".to_string()]);
    }
}

