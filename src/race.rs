//! Raças: a escolha que abre cada jogo novo. Define a ficha inicial e bônus
//! permanentes nos atributos, e não pode ser mudada depois.

use crate::db::ItemStats;
use crate::player::Stats;
use crate::sprites::Textures;
use crate::ui::{draw_text_bottom_centered, draw_text_top, panel, wrap_text, DIM, GREY, YELLOW};
use macroquad::prelude::*;

pub struct RaceDef {
    pub key: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// Ajustes na ficha inicial (vida máxima, ataque, defesa).
    pub hp: i64,
    pub attack: i64,
    pub defense: i64,
    /// Bônus permanentes nos atributos da ficha.
    pub attributes: ItemStats,
    /// Ainda não disponível (aparece como "???").
    pub locked: bool,
}

const fn attrs(physical: i64, mental: i64, ability: i64) -> ItemStats {
    ItemStats {
        item_level: 0,
        physical,
        mental,
        ability,
    }
}

pub const RACES: &[RaceDef] = &[
    RaceDef {
        key: "humano",
        name: "Humano",
        blurb: "Equilibrado e adaptável",
        hp: 0,
        attack: 0,
        defense: 0,
        attributes: attrs(1, 1, 1),
        locked: false,
    },
    RaceDef {
        key: "anao",
        name: "Anão",
        blurb: "Duro como a pedra da montanha",
        hp: 8,
        attack: 0,
        defense: 2,
        attributes: attrs(1, 0, -1),
        locked: false,
    },
    RaceDef {
        key: "elfo",
        name: "Elfo",
        blurb: "Frágil, porém extremamente hábil",
        hp: -4,
        attack: 0,
        defense: -1,
        attributes: attrs(0, 2, 3),
        locked: false,
    },
    RaceDef {
        key: "barbaro",
        name: "Bárbaro",
        blurb: "Força bruta e sangue quente",
        hp: 6,
        attack: 3,
        defense: -1,
        attributes: attrs(3, -1, 0),
        locked: false,
    },
    RaceDef {
        key: "besta",
        name: "Besta",
        blurb: "Instintos afiados da floresta",
        hp: 2,
        attack: 1,
        defense: 0,
        attributes: attrs(2, 1, 2),
        locked: false,
    },
    RaceDef {
        key: "???",
        name: "???",
        blurb: "Algo dorme dentro de você",
        hp: 0,
        attack: 0,
        defense: 0,
        attributes: attrs(0, 0, 0),
        locked: true,
    },
];

/// Colunas da grade de raças.
pub const GRID_COLS: usize = 3;

/// Definição de uma raça pela chave.
pub fn race(key: &str) -> Option<&'static RaceDef> {
    RACES.iter().find(|r| r.key == key)
}

impl RaceDef {
    /// Ficha inicial dessa raça (nível 1) sobre a base do jogo.
    pub fn stats(&self) -> Stats {
        let mut s = Stats::new();
        s.max_hp = (s.max_hp + self.hp).max(5);
        s.hp = s.max_hp;
        s.attack += self.attack;
        s.defense += self.defense;
        s
    }

    /// Modificadores em texto, por exemplo "+8 vida, +2 defesa, -1 habilidade".
    pub fn summary(&self) -> String {
        let signed = |v: i64| if v > 0 { format!("+{}", v) } else { format!("{}", v) };
        let mut parts = Vec::new();
        if self.hp != 0 {
            parts.push(format!("{} vida", signed(self.hp)));
        }
        if self.attack != 0 {
            parts.push(format!("{} ataque", signed(self.attack)));
        }
        if self.defense != 0 {
            parts.push(format!("{} defesa", signed(self.defense)));
        }
        if self.attributes.physical != 0 {
            parts.push(format!("{} físico", signed(self.attributes.physical)));
        }
        if self.attributes.mental != 0 {
            parts.push(format!("{} mental", signed(self.attributes.mental)));
        }
        if self.attributes.ability != 0 {
            parts.push(format!("{} habilidade", signed(self.attributes.ability)));
        }
        if parts.is_empty() {
            "sem modificadores".to_string()
        } else {
            parts.join(", ")
        }
    }
}

/// Move a seleção na grade de raças (3 colunas × 2 linhas).
pub fn move_selection(current: usize, up: bool, down: bool, left: bool, right: bool) -> usize {
    let len = RACES.len();
    let mut i = current.min(len - 1);
    if right && (i % GRID_COLS) + 1 < GRID_COLS && i + 1 < len {
        i += 1;
    }
    if left && i % GRID_COLS > 0 {
        i -= 1;
    }
    if down && i + GRID_COLS < len {
        i += GRID_COLS;
    }
    if up && i >= GRID_COLS {
        i -= GRID_COLS;
    }
    i
}

/// Tela de escolha de raça, no estilo "SELECT YOUR CHARACTER": faixa de título,
/// grade de cartões com retrato, nome e modificadores, e confirmação.
pub fn draw_selection(selected: usize, question: Option<&str>, tex: &Textures, sw: f32, sh: f32) {
    let (w, h) = (sw - 40.0, sh - 40.0);
    let (x, y) = (20.0, 20.0);
    panel(x, y, w, h);
    let gap = sh * 0.03;

    // Faixa do título
    let title = "ESCOLHA SUA RAÇA";
    let tsize = (sh * 0.045).clamp(18.0, 26.0);
    let tw = measure_text(title, None, tsize as u16, 1.0).width + 48.0;
    let bar_h = tsize * 1.9;
    let (tx, ty) = ((sw - tw) / 2.0, y + gap);
    draw_rectangle(tx, ty, tw, bar_h, Color::new(0.80, 0.80, 0.82, 1.0));
    let td = measure_text(title, None, tsize as u16, 1.0);
    draw_text_top(title, sw / 2.0 - td.width / 2.0, ty + (bar_h - td.height) / 2.0, tsize, Color::new(0.10, 0.10, 0.12, 1.0));

    // Grade de cartões
    let grid_top = ty + bar_h + gap;
    let grid_bottom = y + h - gap;
    let card_w = ((w - gap * 4.0) / GRID_COLS as f32).min(sw * 0.24);
    let card_h = (grid_bottom - grid_top - gap) / 2.0;
    let grid_w = card_w * GRID_COLS as f32 + gap * (GRID_COLS as f32 - 1.0);
    let grid_x = (sw - grid_w) / 2.0;

    for (i, def) in RACES.iter().enumerate() {
        let (col, row) = (i % GRID_COLS, i / GRID_COLS);
        let (cx, cy) = (
            grid_x + col as f32 * (card_w + gap),
            grid_top + row as f32 * (card_h + gap),
        );
        let is_selected = i == selected && question.is_none();
        draw_rectangle(cx, cy, card_w, card_h, Color::new(0.12, 0.12, 0.16, 1.0));
        let border = if is_selected { 3.0 } else { 2.0 };
        let border_color = if is_selected { YELLOW } else { Color::new(0.45, 0.45, 0.50, 1.0) };
        draw_rectangle(cx, cy, card_w, border, border_color);
        draw_rectangle(cx, cy + card_h - border, card_w, border, border_color);
        draw_rectangle(cx, cy, border, card_h, border_color);
        draw_rectangle(cx + card_w - border, cy, border, card_h, border_color);

        // Retrato ampliado, mantendo a proporção do sprite (o bárbaro é 24×32);
        // a raça bloqueada é uma silhueta
        let portrait = &tex.race_portraits[i];
        let ph = card_h * 0.56;
        let pw = ph * portrait.width() / portrait.height();
        let (px, py) = (cx + (card_w - pw) / 2.0, cy + card_h * 0.06);
        let tint = if def.locked {
            Color::new(0.04, 0.04, 0.07, 1.0)
        } else {
            WHITE
        };
        draw_texture_ex(
            portrait,
            px,
            py,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(pw, ph)),
                ..Default::default()
            },
        );

        // Nome, frase e modificadores
        let name_y = py + ph + card_h * 0.04;
        let name = if def.locked { "???" } else { def.name };
        draw_text_top(name, cx + 12.0, name_y, (sh * 0.032).clamp(15.0, 20.0), if is_selected { YELLOW } else { WHITE });
        let detail = if def.locked { "???" } else { def.blurb };
        let mut dy = name_y + (sh * 0.03).clamp(14.0, 18.0);
        let small = (sh * 0.022).clamp(11.0, 14.0);
        let line_h = (sh * 0.026).clamp(13.0, 16.0);
        for line in wrap_text(detail, card_w - 24.0, small) {
            draw_text_top(&line, cx + 12.0, dy, small, if def.locked { DIM } else { GREY });
            dy += line_h;
        }
        if !def.locked {
            for line in wrap_text(&def.summary(), card_w - 24.0, small) {
                draw_text_top(&line, cx + 12.0, dy, small, GREY);
                dy += line_h;
            }
        }
    }

    // Confirmação: a raça é para sempre
    if let Some(question) = question {
        let (cw, ch) = (640.0_f32.min(sw - 40.0), 150.0_f32.min(sh - 40.0));
        let (cx, cy) = ((sw - cw) / 2.0, (sh - ch) / 2.0);
        panel(cx, cy, cw, ch);
        let mut qy = cy + 18.0;
        for line in wrap_text(question, cw - 48.0, 16.0) {
            draw_text_top(&line, cx + 24.0, qy, 16.0, WHITE);
            qy += 22.0;
        }
        draw_text_bottom_centered("Enter: confirmar      Esc: voltar", cx, cw, cy + ch - 12.0, 15.0, YELLOW);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ficha_inicial_reflete_a_raca() {
        let humano = race("humano").unwrap().stats();
        assert_eq!((humano.max_hp, humano.attack, humano.defense), (20, 5, 3));

        let anao = race("anao").unwrap().stats();
        assert_eq!((anao.max_hp, anao.attack, anao.defense), (28, 5, 5));
        assert_eq!(anao.hp, 28);

        let elfo = race("elfo").unwrap().stats();
        assert_eq!((elfo.max_hp, elfo.attack, elfo.defense), (16, 5, 2));

        let barbaro = race("barbaro").unwrap().stats();
        assert_eq!((barbaro.max_hp, barbaro.attack, barbaro.defense), (26, 8, 2));

        // A raça bloqueada existe no catálogo mas não é jogável
        assert!(race("???").unwrap().locked);
        assert!(race("desconhecida").is_none());
    }

    #[test]
    fn resumo_lista_so_o_que_muda() {
        assert_eq!(race("humano").unwrap().summary(), "+1 físico, +1 mental, +1 habilidade");
        assert_eq!(race("anao").unwrap().summary(), "+8 vida, +2 defesa, +1 físico, -1 habilidade");
    }

    #[test]
    fn navegacao_na_grade_de_racas() {
        let mut i = 0;
        i = move_selection(i, false, false, false, true);
        assert_eq!(i, 1);
        i = move_selection(i, false, false, true, false);
        assert_eq!(i, 0);
        i = move_selection(i, false, false, true, false); // não sai da grade
        assert_eq!(i, 0);
        i = move_selection(i, false, true, false, false);
        assert_eq!(i, 3);
        i = move_selection(i, true, false, false, false);
        assert_eq!(i, 0);
        i = move_selection(i, false, true, false, false);
        i = move_selection(i, false, true, false, false); // última linha: não desce mais
        assert_eq!(i, 3);
    }
}
