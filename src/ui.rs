//! Telas de interface: menu de pausa, inventário e ficha de personagem.
//!
//! Enquanto uma tela está aberta o jogo fica pausado. A navegação é feita
//! com W/S ou setas, confirmação com Enter/E e retorno com Esc.

use crate::db::ItemStack;
use crate::player::Player;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Menu,
    Inventory,
    Character,
}

pub const MENU_OPTIONS: &[&str] = &["Salvar jogo", "Inventário", "Personagem", "Sair do jogo"];

/// Quantos itens cabem na lista do inventário sem rolar.
const INVENTORY_ROWS: usize = 7;

const YELLOW: Color = Color::new(0.95, 0.79, 0.30, 1.0);
const GREY: Color = Color::new(0.78, 0.78, 0.85, 1.0);
const GREEN: Color = Color::new(0.56, 0.94, 0.63, 1.0);

pub struct Ui {
    pub screen: Option<Screen>,
    pub selected: usize,
    /// Mensagem de feedback dentro da tela (ex.: "Jogo salvo!").
    pub status: Option<String>,
    /// Inventário carregado do banco ao abrir a tela.
    pub inventory: Vec<ItemStack>,
}

impl Ui {
    pub fn new() -> Self {
        Ui {
            screen: None,
            selected: 0,
            status: None,
            inventory: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }

    pub fn open(&mut self, screen: Screen) {
        self.screen = Some(screen);
        self.selected = 0;
        self.status = None;
    }

    pub fn close(&mut self) {
        self.screen = None;
        self.status = None;
    }

    /// Move a seleção em uma lista com `len` itens (com wrap-around).
    pub fn move_selection(&mut self, up: bool, down: bool, len: usize) {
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

    pub fn draw(&self, player: &Player, quests_done: usize, quests_total: usize) {
        let (sw, sh) = (screen_width(), screen_height());
        // Escurece o jogo atrás da tela
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
        match self.screen {
            Some(Screen::Menu) => self.draw_menu(sw, sh),
            Some(Screen::Inventory) => self.draw_inventory(sw, sh),
            Some(Screen::Character) => self.draw_character(sw, sh, player, quests_done, quests_total),
            None => {}
        }
    }

    fn draw_menu(&self, sw: f32, sh: f32) {
        let (w, h) = (380.0, 300.0);
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        draw_text_centered("Menu", x, w, y + 20.0, 26.0, YELLOW);

        let mut row_y = y + 76.0;
        for (i, option) in MENU_OPTIONS.iter().enumerate() {
            if i == self.selected {
                draw_rectangle(
                    x + 16.0,
                    row_y - 6.0,
                    w - 32.0,
                    36.0,
                    Color::new(1.0, 1.0, 1.0, 0.12),
                );
                draw_text_top(">", x + 28.0, row_y, 20.0, YELLOW);
            }
            draw_text_top(option, x + 48.0, row_y, 20.0, WHITE);
            row_y += 42.0;
        }

        if let Some(status) = &self.status {
            draw_text_centered(status, x, w, y + h - 56.0, 18.0, GREEN);
        }
        draw_text_centered(
            "W/S ou setas: mover   Enter/E: confirmar   Esc: voltar",
            x,
            w,
            y + h - 30.0,
            14.0,
            GREY,
        );
    }

    fn draw_inventory(&self, sw: f32, sh: f32) {
        let (w, h) = (700.0, 380.0);
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        draw_text_centered("Inventário", x, w, y + 20.0, 26.0, YELLOW);

        // Coluna da lista
        let list_x = x + 24.0;
        let list_w = 320.0;
        if self.inventory.is_empty() {
            draw_text_top("Você não tem itens.", list_x, y + 78.0, 20.0, GREY);
        }
        // Rola a lista para a seleção ficar visível
        let first = if self.selected >= INVENTORY_ROWS {
            self.selected - INVENTORY_ROWS + 1
        } else {
            0
        };
        let mut row_y = y + 78.0;
        for (i, item) in self.inventory.iter().enumerate().skip(first).take(INVENTORY_ROWS) {
            if i == self.selected {
                draw_rectangle(
                    list_x - 6.0,
                    row_y - 6.0,
                    list_w,
                    34.0,
                    Color::new(1.0, 1.0, 1.0, 0.12),
                );
                draw_text_top(">", list_x, row_y, 20.0, YELLOW);
            }
            draw_text_top(&item.name, list_x + 20.0, row_y, 20.0, WHITE);
            let qty = format!("x{}", item.quantity);
            let qty_w = measure_text(&qty, None, 20, 1.0).width;
            draw_text_top(&qty, list_x + list_w - 24.0 - qty_w, row_y, 20.0, GREY);
            row_y += 36.0;
        }

        // Separador e painel de detalhes
        draw_rectangle(x + 356.0, y + 70.0, 1.0, h - 140.0, Color::new(1.0, 1.0, 1.0, 0.15));
        let info_x = x + 380.0;
        let info_w = w - 380.0 - 24.0;
        if let Some(item) = self.inventory.get(self.selected) {
            draw_text_top(&item.name, info_x, y + 78.0, 22.0, YELLOW);
            draw_text_top(kind_label(&item.kind), info_x, y + 110.0, 16.0, GREY);
            let mut line_y = y + 144.0;
            for line in wrap_text(&item.description, info_w, 18.0) {
                draw_text_top(&line, info_x, line_y, 18.0, WHITE);
                line_y += 26.0;
            }
        }

        if let Some(status) = &self.status {
            draw_text_top(status, x + 24.0, y + h - 54.0, 16.0, GREEN);
        }
        draw_text_bottom("Enter/E: usar   Esc: voltar", x + 24.0, y + h - 16.0, 14.0, GREY);
    }

    fn draw_character(
        &self,
        sw: f32,
        sh: f32,
        player: &Player,
        quests_done: usize,
        quests_total: usize,
    ) {
        let (w, h) = (560.0, 440.0);
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        draw_text_centered("Personagem", x, w, y + 20.0, 26.0, YELLOW);

        let s = &player.stats;
        let px = x + 32.0;
        let inner_w = w - 64.0;
        let mut ly = y + 76.0;

        draw_text_top(&player.name, px, ly, 24.0, WHITE);
        ly += 36.0;
        draw_text_top(&format!("Nível {}", s.level), px, ly, 20.0, WHITE);
        ly += 40.0;

        draw_text_top(&format!("Experiência   {} / {}", s.xp, s.xp_to_next()), px, ly, 18.0, GREY);
        ly += 26.0;
        bar(px, ly, inner_w, 14.0, s.xp as f32, s.xp_to_next() as f32, Color::new(0.42, 0.75, 0.94, 1.0));
        ly += 36.0;

        draw_text_top(&format!("Vida   {} / {}", s.hp, s.max_hp), px, ly, 18.0, GREY);
        ly += 26.0;
        bar(px, ly, inner_w, 14.0, s.hp as f32, s.max_hp as f32, Color::new(0.91, 0.36, 0.36, 1.0));
        ly += 40.0;

        draw_text_top(&format!("Ataque   {}", s.attack), px, ly, 20.0, WHITE);
        draw_text_top(&format!("Defesa   {}", s.defense), px + 250.0, ly, 20.0, WHITE);
        ly += 36.0;
        draw_text_top(&format!("Moedas   {}", player.coins), px, ly, 20.0, WHITE);
        ly += 36.0;
        draw_text_top(
            &format!("Missões concluídas   {} / {}", quests_done, quests_total),
            px,
            ly,
            20.0,
            WHITE,
        );
        ly += 36.0;
        draw_text_top(
            &format!("Tempo de jogo   {}", format_time(s.playtime)),
            px,
            ly,
            20.0,
            WHITE,
        );

        draw_text_bottom("Esc: voltar", x + 32.0, y + h - 16.0, 14.0, GREY);
    }
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

// ---------------------------------------------------------------------------
// Peças de interface
// ---------------------------------------------------------------------------

/// Painel escuro com borda clara.
pub fn panel(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, Color::new(0.08, 0.08, 0.12, 0.92));
    let (b, c) = (2.0, Color::new(1.0, 1.0, 1.0, 0.86));
    draw_rectangle(x, y, w, b, c);
    draw_rectangle(x, y + h - b, w, b, c);
    draw_rectangle(x, y, b, h, c);
    draw_rectangle(x + w - b, y, b, h, c);
}

/// Barra de progresso (XP, vida...).
pub fn bar(x: f32, y: f32, w: f32, h: f32, value: f32, max: f32, color: Color) {
    draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.55));
    let ratio = if max > 0.0 { (value / max).clamp(0.0, 1.0) } else { 0.0 };
    draw_rectangle(x, y, w * ratio, h, color);
    let (b, c) = (1.5, Color::new(1.0, 1.0, 1.0, 0.7));
    draw_rectangle(x, y, w, b, c);
    draw_rectangle(x, y + h - b, w, b, c);
    draw_rectangle(x, y, b, h, c);
    draw_rectangle(x + w - b, y, b, h, c);
}

/// Rótulo legível para o tipo do item.
fn kind_label(kind: &str) -> &'static str {
    match kind {
        "consumable" => "Consumível",
        "weapon" => "Arma",
        "armor" => "Armadura",
        "quest" => "Item de missão",
        _ => "Item",
    }
}

/// Quebra um texto em linhas que caibam em `max_width` pixels.
pub fn wrap_text(text: &str, max_width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };
        if !current.is_empty() && measure_text(&candidate, None, size as u16, 1.0).width > max_width {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Formata segundos como hh:mm:ss.
pub fn format_time(seconds: f32) -> String {
    let total = seconds.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", total / 3600, (total / 60) % 60, total % 60)
}

// ---------------------------------------------------------------------------
// Texto: no macroquad o `y` do draw_text é a LINHA-BASE. Os helpers abaixo
// recebem topo / centro vertical / base, que é como pensamos no layout.
// ---------------------------------------------------------------------------

/// Desenha com o topo da linha de texto em `top`.
pub fn draw_text_top(text: &str, x: f32, top: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x, top + d.offset_y, size, color);
}

/// Desenha com a linha centralizada verticalmente dentro de `y..y+h`.
pub fn draw_text_vcenter(text: &str, x: f32, y: f32, h: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x, y + (h - d.height) / 2.0 + d.offset_y, size, color);
}

/// Desenha com a base da linha de texto em `bottom`.
pub fn draw_text_bottom(text: &str, x: f32, bottom: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x, bottom - d.height + d.offset_y, size, color);
}

/// Desenha centralizado horizontalmente na faixa `x..x+w`, com o topo em `top`.
pub fn draw_text_centered(text: &str, x: f32, w: f32, top: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x + (w - d.width) / 2.0, top + d.offset_y, size, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecao_da_lista_dá_a_volta() {
        let mut ui = Ui::new();
        ui.open(Screen::Menu);
        assert_eq!(ui.selected, 0);

        ui.move_selection(false, true, MENU_OPTIONS.len());
        assert_eq!(ui.selected, 1);
        ui.move_selection(false, false, 0); // lista vazia não entra em pânico e zera a seleção
        assert_eq!(ui.selected, 0);
        ui.move_selection(false, true, MENU_OPTIONS.len());
        assert_eq!(ui.selected, 1);
        ui.move_selection(false, true, MENU_OPTIONS.len());
        assert_eq!(ui.selected, 2);
        ui.move_selection(true, false, MENU_OPTIONS.len());
        assert_eq!(ui.selected, 1);
        ui.move_selection(true, false, MENU_OPTIONS.len());
        assert_eq!(ui.selected, 0);
        ui.move_selection(true, false, MENU_OPTIONS.len()); // dá a volta
        assert_eq!(ui.selected, MENU_OPTIONS.len() - 1);
    }

    #[test]
    fn formata_tempo_de_jogo() {
        assert_eq!(format_time(0.0), "00:00:00");
        assert_eq!(format_time(65.9), "00:01:05");
        assert_eq!(format_time(3723.0), "01:02:03");
        assert_eq!(format_time(-5.0), "00:00:00");
    }
}
