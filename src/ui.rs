//! Telas de interface: menu de pausa, inventário, equipamentos e ficha.
//!
//! Enquanto uma tela está aberta o jogo fica pausado. A navegação é feita
//! com W/S ou setas, confirmação com Enter/E e retorno com Esc. Na tela de
//! personagem, A/D ou as setas laterais trocam entre os espaços de
//! equipamento (esquerda) e os itens da mochila (direita).

use crate::db::{slot_label, ItemStack, ItemStats, SlotInfo, SLOTS};
use crate::enemy::{essence_bonus, essence_name, essence_rank};
use crate::npc::SANTO_REMOVAL_PRICE;
use crate::player::{combat_index, Player};
use crate::settings::Settings;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Menu,
    Slots,
    Inventory,
    Character,
    Essences,
    Settings,
    /// Escolha de raça antes de um jogo novo (desenhada por `race.rs`).
    Race,
}

/// O que a tela de slots está fazendo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotMode {
    Save,
    Load,
    New,
}

impl SlotMode {
    pub fn title(self) -> &'static str {
        match self {
            SlotMode::Save => "Salvar jogo",
            SlotMode::Load => "Carregar jogo",
            SlotMode::New => "Novo jogo",
        }
    }
}

/// O que a tela de essências está fazendo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EssenceMode {
    /// Equipar uma essência do acervo (permanente).
    Equip,
    /// O Santo remove uma essência equipada, mediante pagamento.
    Remove,
}

/// Uma essência do acervo, para a tela de essências.
#[derive(Clone, Debug, PartialEq)]
pub struct EssenceRow {
    pub key: String,
    pub name: String,
    pub rank: i64,
    pub count: i64,
    pub equipped: bool,
    pub bonus: String,
}

pub const MENU_OPTIONS: &[&str] = &[
    "Salvar jogo",
    "Carregar jogo",
    "Novo jogo",
    "Inventário",
    "Personagem",
    "Essências",
    "Configurações",
    "Sair do jogo",
];

pub const SETTINGS_OPTIONS: &[&str] = &["Tela cheia", "Voltar"];

/// Quantos itens cabem na lista do inventário sem rolar.
const INVENTORY_ROWS: usize = 7;
/// Quantos itens cabem na lista de equipamento sem rolar.
const EQUIPMENT_ROWS: usize = 9;

pub const YELLOW: Color = Color::new(0.95, 0.79, 0.30, 1.0);
pub const GREY: Color = Color::new(0.78, 0.78, 0.85, 1.0);
pub const DIM: Color = Color::new(0.45, 0.45, 0.52, 1.0);
pub const GREEN: Color = Color::new(0.56, 0.94, 0.63, 1.0);

pub struct Ui {
    pub screen: Option<Screen>,
    pub selected: usize,
    /// Mensagem de feedback dentro da tela (ex.: "Jogo salvo!").
    pub status: Option<String>,
    /// Inventário carregado do banco ao abrir a tela.
    pub inventory: Vec<ItemStack>,

    // Tela de personagem / equipamento
    /// `true` = a seleção está na coluna dos itens; `false` = nos espaços.
    pub eq_on_items: bool,
    pub eq_selected: usize,
    /// Itens equipados por espaço, carregados do banco.
    pub equipment: Vec<(String, ItemStack)>,
    /// Itens da mochila que podem ser equipados.
    pub eq_items: Vec<ItemStack>,
    pub eq_status: Option<String>,

    // Tela de slots de salvamento
    pub slots_mode: SlotMode,
    /// Resumo de cada slot (`None` = vazio), na ordem 1..=8.
    pub slots: Vec<Option<SlotInfo>>,
    pub slot_selected: usize,
    /// Aguardando confirmação (sobrescrever, carregar ou apagar).
    pub slot_confirm: bool,
    pub slot_status: Option<String>,

    // Tela de essências
    pub essence_mode: EssenceMode,
    pub essence_rows: Vec<EssenceRow>,
    pub essence_selected: usize,
    /// Pergunta da confirmação (equipar ou remover), quando aberta.
    pub essence_question: Option<String>,
    pub essence_status: Option<String>,

    // Tela de escolha de raça
    pub race_selected: usize,
    pub race_question: Option<String>,
}

impl Ui {
    pub fn new() -> Self {
        Ui {
            screen: None,
            selected: 0,
            status: None,
            inventory: Vec::new(),
            eq_on_items: false,
            eq_selected: 0,
            equipment: Vec::new(),
            eq_items: Vec::new(),
            eq_status: None,
            slots_mode: SlotMode::Save,
            slots: vec![None; 8],
            slot_selected: 0,
            slot_confirm: false,
            slot_status: None,
            essence_mode: EssenceMode::Equip,
            essence_rows: Vec::new(),
            essence_selected: 0,
            essence_question: None,
            essence_status: None,
            race_selected: 0,
            race_question: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }

    pub fn open(&mut self, screen: Screen) {
        self.screen = Some(screen);
        self.selected = 0;
        self.status = None;
        self.eq_on_items = false;
        self.eq_selected = 0;
        self.eq_status = None;
        self.slot_confirm = false;
        self.slot_status = None;
        self.essence_selected = 0;
        self.essence_question = None;
        self.essence_status = None;
        self.race_selected = 0;
        self.race_question = None;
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

    /// Move a seleção dentro da coluna ativa da tela de equipamento.
    pub fn move_equipment_selection(&mut self, up: bool, down: bool) {
        let len = if self.eq_on_items {
            self.eq_items.len()
        } else {
            SLOTS.len()
        };
        if len == 0 {
            self.eq_selected = 0;
            return;
        }
        if down {
            self.eq_selected = (self.eq_selected + 1) % len;
        }
        if up {
            self.eq_selected = (self.eq_selected + len - 1) % len;
        }
    }

    /// Troca de coluna na tela de equipamento.
    pub fn switch_equipment_column(&mut self, to_items: bool) {
        self.eq_on_items = to_items;
        self.eq_selected = 0;
        self.eq_status = None;
    }

    /// Move a seleção na grade 2 × 4 dos slots de salvamento.
    pub fn move_slot_selection(&mut self, up: bool, down: bool, left: bool, right: bool) {
        let cols = 2;
        let len = self.slots.len().max(1);
        let mut index = self.slot_selected.min(len - 1);
        if right && index % cols < cols - 1 && index + 1 < len {
            index += 1;
        }
        if left && index % cols > 0 {
            index -= 1;
        }
        if down && index + cols < len {
            index += cols;
        }
        if up && index >= cols {
            index -= cols;
        }
        self.slot_selected = index;
        self.slot_status = None;
    }

    /// Move a seleção na lista de essências.
    pub fn move_essence_selection(&mut self, up: bool, down: bool) {
        let len = self.essence_rows.len();
        if len == 0 {
            self.essence_selected = 0;
            return;
        }
        if down {
            self.essence_selected = (self.essence_selected + 1) % len;
        }
        if up {
            self.essence_selected = (self.essence_selected + len - 1) % len;
        }
        self.essence_status = None;
    }

    pub fn draw(
        &self,
        player: &Player,
        essences: &[(String, i64)],
        quests_done: usize,
        quests_total: usize,
        current_slot: usize,
        settings: &Settings,
    ) {
        let (sw, sh) = (screen_width(), screen_height());
        // Escurece o jogo atrás da tela
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
        match self.screen {
            Some(Screen::Menu) => self.draw_menu(sw, sh),
            Some(Screen::Slots) => self.draw_slots(sw, sh, current_slot),
            Some(Screen::Inventory) => self.draw_inventory(sw, sh),
            Some(Screen::Character) => {
                self.draw_character(sw, sh, player, essences, quests_done, quests_total)
            }
            Some(Screen::Essences) => self.draw_essences(sw, sh),
            Some(Screen::Settings) => self.draw_settings(sw, sh, settings),
            // A tela de raça precisa das texturas: é desenhada por `race.rs`
            Some(Screen::Race) => {}
            None => {}
        }
    }

    fn draw_settings(&self, sw: f32, sh: f32, settings: &Settings) {
        let (w, h) = (520.0_f32.min(sw - 40.0), 300.0_f32.min(sh - 40.0));
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        draw_text_centered("Configurações", x, w, y + 18.0, 24.0, YELLOW);
        let on_off = |value: bool| if value { "Sim" } else { "Não" };
        let rows = [
            format!("Tela cheia: {}", on_off(settings.fullscreen)),
            "Voltar".to_string(),
        ];
        let mut row_y = y + 70.0;
        for (i, row) in rows.iter().enumerate() {
            if i == self.selected {
                highlight(x + 20.0, row_y - 6.0, w - 40.0, 36.0);
                draw_text_top(">", x + 32.0, row_y, 20.0, YELLOW);
            }
            draw_text_top(row, x + 56.0, row_y, 20.0, WHITE);
            row_y += 46.0;
        }
    }

    fn draw_menu(&self, sw: f32, sh: f32) {
        let (w, h) = (380.0_f32.min(sw - 40.0), 430.0_f32.min(sh - 40.0));
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        draw_text_centered("Menu", x, w, y + 18.0, 26.0, YELLOW);

        let mut row_y = y + 66.0;
        for (i, option) in MENU_OPTIONS.iter().enumerate() {
            if i == self.selected {
                highlight(x + 16.0, row_y - 6.0, w - 32.0, 34.0);
                draw_text_top(">", x + 28.0, row_y, 20.0, YELLOW);
            }
            draw_text_top(option, x + 48.0, row_y, 20.0, WHITE);
            row_y += 38.0;
        }

        if let Some(status) = &self.status {
            draw_text_centered(status, x, w, y + h - 48.0, 18.0, GREEN);
        }
    }

    fn draw_slots(&self, sw: f32, sh: f32, current_slot: usize) {
        let (w, h) = (720.0_f32.min(sw - 40.0), 470.0_f32.min(sh - 40.0));
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        draw_text_centered(self.slots_mode.title(), x, w, y + 14.0, 24.0, YELLOW);

        let (card_w, card_h, gap) = (336.0, 82.0, 12.0);
        for (i, slot) in self.slots.iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            let (cx, cy) = (
                x + 16.0 + col as f32 * (card_w + gap),
                y + 64.0 + row as f32 * (card_h + gap),
            );
            let selected = i == self.slot_selected && !self.slot_confirm;
            draw_rectangle(cx, cy, card_w, card_h, Color::new(0.0, 0.0, 0.0, 0.35));
            if selected {
                highlight(cx, cy, card_w, card_h);
                draw_rectangle(cx, cy, 3.0, card_h, YELLOW);
            }
            draw_text_top(&format!("Slot {}", i + 1), cx + 12.0, cy + 8.0, 14.0, YELLOW);
            if i + 1 == current_slot {
                draw_text_top("em uso", cx + 70.0, cy + 9.0, 12.0, DIM);
            }
            match slot {
                Some(info) => {
                    draw_text_top(
                        &format!("{} · Nv {} · {} moedas", info.name, info.level, info.coins),
                        cx + 12.0,
                        cy + 28.0,
                        15.0,
                        WHITE,
                    );
                    draw_text_top(
                        &format!("{} · {}", format_time(info.playtime), info.saved_at),
                        cx + 12.0,
                        cy + 54.0,
                        13.0,
                        GREY,
                    );
                }
                None => draw_text_top("vazio", cx + 12.0, cy + 32.0, 15.0, DIM),
            }
        }

        if let Some(status) = &self.slot_status {
            draw_text_top(status, x + 16.0, y + h - 36.0, 15.0, GREEN);
        }
        // Confirmação de sobrescrita, carga ou novo jogo
        if self.slot_confirm {
            let (cw, ch) = (560.0, 120.0);
            let (cx, cy) = ((sw - cw) / 2.0, (sh - ch) / 2.0);
            panel(cx, cy, cw, ch);
            if let Some(status) = &self.slot_status {
                draw_text_centered(status, cx, cw, cy + 22.0, 17.0, WHITE);
            }
            draw_text_centered("Enter: sim      Esc: não", cx, cw, cy + ch - 36.0, 15.0, YELLOW);
        }
    }

    fn draw_inventory(&self, sw: f32, sh: f32) {
        let (w, h) = (700.0_f32.min(sw - 40.0), 380.0_f32.min(sh - 40.0));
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
                highlight(list_x - 6.0, row_y - 6.0, list_w, 34.0);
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
            draw_text_top(
                &format!(
                    "{}{}",
                    kind_label(&item.kind),
                    item.slot
                        .as_deref()
                        .map(|s| format!("  ·  {}", slot_label(s)))
                        .unwrap_or_default()
                ),
                info_x,
                y + 110.0,
                16.0,
                GREY,
            );
            let mut line_y = y + 144.0;
            for line in wrap_text(&item.description, info_w, 18.0) {
                draw_text_top(&line, info_x, line_y, 18.0, WHITE);
                line_y += 26.0;
            }
            let stats = item.stats();
            if stats != ItemStats::default() {
                draw_text_top(
                    &format!(
                        "Físico {}   Mental {}   Habilidade {}   Nível do item {}",
                        stats.physical, stats.mental, stats.ability, stats.item_level
                    ),
                    info_x,
                    line_y + 8.0,
                    16.0,
                    GREY,
                );
            }
        }

        if let Some(status) = &self.status {
            draw_text_top(status, x + 24.0, y + h - 54.0, 16.0, GREEN);
        }
    }

    fn draw_essences(&self, sw: f32, sh: f32) {
        let (w, h) = (680.0_f32.min(sw - 40.0), 440.0_f32.min(sh - 40.0));
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        panel(x, y, w, h);
        let (title, subtitle) = match self.essence_mode {
            EssenceMode::Equip => (
                "Essências",
                "Equipar é permanente; só um Santo desfaz.".to_string(),
            ),
            EssenceMode::Remove => (
                "Ritual do Santo",
                format!("{} moedas por essência removida. O bônus será perdido.", SANTO_REMOVAL_PRICE),
            ),
        };
        draw_text_centered(title, x, w, y + 14.0, 24.0, YELLOW);
        draw_text_top(&subtitle, x + 24.0, y + 46.0, 14.0, GREY);

        if self.essence_rows.is_empty() {
            let empty = match self.essence_mode {
                EssenceMode::Equip => "Você ainda não coletou nenhuma essência.",
                EssenceMode::Remove => "Nenhuma essência está equipada.",
            };
            draw_text_top(empty, x + 24.0, y + 90.0, 16.0, DIM);
        }

        let mut row_y = y + 78.0;
        for (i, row) in self.essence_rows.iter().enumerate() {
            let selected = i == self.essence_selected && self.essence_question.is_none();
            if selected {
                highlight(x + 16.0, row_y - 6.0, w - 32.0, 48.0);
                draw_text_top(">", x + 24.0, row_y, 16.0, YELLOW);
            }
            draw_text_top(&format!("{} - RANK {}", row.name.to_uppercase(), row.rank), x + 44.0, row_y, 16.0, WHITE);
            let state = if row.equipped { "EQUIPADA" } else { "na coleção" };
            let state_w = measure_text(state, None, 14, 1.0).width;
            draw_text_top(
                state,
                x + w - 24.0 - state_w,
                row_y + 1.0,
                14.0,
                if row.equipped { GREEN } else { GREY },
            );
            // O bônus só é revelado depois de equipada
            let detail = if row.equipped {
                format!("x{}   Bônus: {}", row.count, row.bonus)
            } else {
                format!("x{}   Efeito: desconhecido até equipar", row.count)
            };
            draw_text_top(&detail, x + 44.0, row_y + 22.0, 14.0, if row.equipped { GREY } else { DIM });
            row_y += 56.0;
        }

        if let Some(status) = &self.essence_status {
            draw_text_top(status, x + 24.0, y + h - 40.0, 15.0, GREEN);
        }

        if let Some(question) = &self.essence_question {
            let (cw, ch) = (600.0_f32.min(sw - 40.0), 150.0_f32.min(sh - 40.0));
            let (cx, cy) = ((sw - cw) / 2.0, (sh - ch) / 2.0);
            panel(cx, cy, cw, ch);
            let mut qy = cy + 18.0;
            for line in wrap_text(question, cw - 48.0, 16.0) {
                draw_text_top(&line, cx + 24.0, qy, 16.0, WHITE);
                qy += 22.0;
            }
            draw_text_bottom_centered("Enter: confirmar      Esc: cancelar", cx, cw, cy + ch - 12.0, 15.0, YELLOW);
        }
    }

    fn draw_character(
        &self,
        sw: f32,
        sh: f32,
        player: &Player,
        essences: &[(String, i64)],
        quests_done: usize,
        quests_total: usize,
    ) {
        let (w, h) = (sw - 40.0, sh - 40.0);
        let (x, y) = (20.0, 20.0);
        panel(x, y, w, h);
        draw_text_centered("Personagem", x, w, y + 14.0, 24.0, YELLOW);

        draw_text_top(
            &format!("{}   Nível {}", player.name, player.stats.level),
            x + 24.0,
            y + 50.0,
            18.0,
            WHITE,
        );
        let info = format!(
            "Moedas {}   Missões {}/{}   Tempo {}",
            player.coins,
            quests_done,
            quests_total,
            format_time(player.stats.playtime)
        );
        let info_w = measure_text(&info, None, 14, 1.0).width;
        draw_text_top(&info, x + w - 24.0 - info_w, y + 54.0, 14.0, GREY);

        // Três colunas: espaços (esquerda), atributos (centro), mochila (direita).
        // Em 960 px de largura elas ficam justas; o espaço extra de janelas
        // maiores é repartido entre as três.
        let extra = (w - 936.0).max(0.0);
        let left_w = 330.0 + extra * 0.35;
        let mid_w = 300.0 + extra * 0.35;
        let right_w = 210.0 + extra * 0.30;
        let left_x = x + 24.0;
        let mid_x = left_x + left_w + 24.0;
        let right_x = mid_x + mid_w + 24.0;
        let row_h = 34.0;
        let top = y + 96.0;

        // Espaços de equipamento
        draw_text_top("EQUIPAMENTO", left_x, top, 14.0, YELLOW);
        for (i, (slot, label)) in SLOTS.iter().enumerate() {
            let row_y = top + 28.0 + i as f32 * row_h;
            let selected = !self.eq_on_items && i == self.eq_selected;
            if selected {
                highlight(left_x - 4.0, row_y - 5.0, left_w, row_h - 4.0);
                draw_text_top(">", left_x + 2.0, row_y, 15.0, YELLOW);
            }
            draw_text_top(label, left_x + 22.0, row_y, 15.0, GREY);
            let equipped = self
                .equipment
                .iter()
                .find(|(s, _)| s == slot)
                .map(|(_, item)| item.name.as_str());
            match equipped {
                Some(name) => draw_text_top(name, left_x + 178.0, row_y, 15.0, WHITE),
                None => draw_text_top("---", left_x + 178.0, row_y, 15.0, DIM),
            }
        }

        // Itens da mochila que podem ser equipados
        draw_text_top("ITENS", right_x, top, 14.0, YELLOW);
        if self.eq_items.is_empty() {
            draw_text_top("Sem itens para equipar.", right_x, top + 28.0, 15.0, GREY);
        }
        let first = if self.eq_selected >= EQUIPMENT_ROWS {
            self.eq_selected - EQUIPMENT_ROWS + 1
        } else {
            0
        };
        for (i, item) in self
            .eq_items
            .iter()
            .enumerate()
            .skip(first)
            .take(EQUIPMENT_ROWS)
        {
            let row_y = top + 28.0 + (i - first) as f32 * row_h;
            let selected = self.eq_on_items && i == self.eq_selected;
            if selected {
                highlight(right_x - 4.0, row_y - 5.0, right_w, row_h - 4.0);
                draw_text_top(">", right_x + 2.0, row_y, 15.0, YELLOW);
            }
            draw_text_top(&item.name, right_x + 22.0, row_y, 15.0, WHITE);
            if item.quantity > 1 {
                let qty = format!("x{}", item.quantity);
                let qty_w = measure_text(&qty, None, 14, 1.0).width;
                draw_text_top(&qty, right_x + right_w - 8.0 - qty_w, row_y + 1.0, 14.0, GREY);
            }
        }

        // Atributos, com a prévia do que muda ao confirmar a seleção
        let delta = equipment_delta(self.eq_on_items, self.eq_selected, &self.equipment, &self.eq_items);
        let rows: [(&str, i64, i64); 5] = [
            ("FÍSICO", player.physical(), delta.physical),
            ("MENTAL", player.mental(), delta.mental),
            ("HABILIDADE", player.ability(), delta.ability),
            ("ITEM LEVEL", player.item_level(), delta.item_level),
            (
                "OVERALL COMBAT INDEX",
                player.overall(),
                combat_index(delta.physical, delta.mental, delta.ability, delta.item_level),
            ),
        ];
        let preview = if self.eq_on_items {
            self.eq_items.get(self.eq_selected).map(|i| i.name.as_str())
        } else {
            None
        };
        if let Some(name) = preview {
            draw_text_top(&format!("Equipando: {}", name), mid_x, top, 13.0, YELLOW);
        }
        for (i, (label, value, change)) in rows.iter().enumerate() {
            let row_y = top + 28.0 + i as f32 * 28.0;
            draw_text_top(label, mid_x, row_y, 15.0, GREY);
            draw_text_top(&value.to_string(), mid_x + 190.0, row_y, 15.0, WHITE);
            if *change != 0 {
                draw_text_top(
                    &format!("(NEW {}{})", if *change > 0 { "+" } else { "" }, change),
                    mid_x + 228.0,
                    row_y + 1.0,
                    13.0,
                    YELLOW,
                );
            }
        }
        let mut cy = top + 28.0 + 5.0 * 28.0 + 6.0;
        draw_text_top(
            &format!("Ataque {}   Defesa {}", player.attack_total(), player.defense_total()),
            mid_x,
            cy,
            14.0,
            WHITE,
        );
        cy += 32.0;
        draw_text_top("ESSÊNCIAS OBTIDAS", mid_x, cy, 14.0, YELLOW);
        cy += 24.0;
        if essences.is_empty() {
            draw_text_top("Nenhuma essência coletada.", mid_x, cy, 15.0, DIM);
        }
        // Cada essência em duas linhas: nome, rank e estado; depois o bônus
        for (key, count) in essences.iter().take(2) {
            let equipped = player.equipped_essences.iter().any(|k| k == key);
            draw_text_top(
                &format!(
                    "{} - RANK {}{}",
                    essence_name(key).to_uppercase(),
                    essence_rank(*count),
                    if equipped { "  · EQUIPADA" } else { "" }
                ),
                mid_x,
                cy,
                15.0,
                if equipped { WHITE } else { GREY },
            );
            cy += 20.0;
            // Bônus só aparece para essências já equipadas
            let detail = if equipped {
                essence_bonus(key).describe()
            } else {
                "efeito desconhecido até equipar".to_string()
            };
            draw_text_top(&detail, mid_x + 16.0, cy, 13.0, if equipped { GREEN } else { DIM });
            cy += 24.0;
        }
        if essences.len() > 2 {
            draw_text_top(&format!("... e mais {}", essences.len() - 2), mid_x, cy, 13.0, DIM);
        }

        // Rodapé
        if let Some(status) = &self.eq_status {
            draw_text_top(status, x + 24.0, y + h - 44.0, 15.0, GREEN);
        }
    }
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

/// Variação dos atributos com a ação selecionada na tela de equipamento:
/// equipar o item marcado na mochila (coluna da direita) ou remover o item
/// do espaço marcado (coluna da esquerda).
pub fn equipment_delta(
    on_items: bool,
    selected: usize,
    equipment: &[(String, ItemStack)],
    items: &[ItemStack],
) -> ItemStats {
    let equipped = |slot: &str| {
        equipment
            .iter()
            .find(|(s, _)| s == slot)
            .map(|(_, item)| item)
    };
    if on_items {
        match items.get(selected) {
            Some(item) => ItemStats::between(item.slot.as_deref().and_then(equipped), Some(item)),
            None => ItemStats::default(),
        }
    } else {
        match SLOTS.get(selected) {
            Some((slot, _)) => ItemStats::between(equipped(slot), None),
            None => ItemStats::default(),
        }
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

/// Faixa que marca a linha selecionada.
fn highlight(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, Color::new(1.0, 1.0, 1.0, 0.12));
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
        "armor" => "Equipamento",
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

/// Centralizado na faixa `x..x+w`, com a base da linha em `bottom`.
pub fn draw_text_bottom_centered(text: &str, x: f32, w: f32, bottom: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x + (w - d.width) / 2.0, bottom - d.height + d.offset_y, size, color);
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

    fn item(key: &str, slot: Option<&str>, item_level: i64, physical: i64, mental: i64, ability: i64) -> ItemStack {
        ItemStack {
            key: key.into(),
            name: key.into(),
            description: String::new(),
            kind: "armor".into(),
            effect: None,
            quantity: 1,
            slot: slot.map(str::to_string),
            item_level,
            physical,
            mental,
            ability,
        }
    }

    #[test]
    fn troca_de_coluna_do_equipamento() {
        let mut ui = Ui::new();
        ui.eq_items = vec![item("a", Some("ring"), 1, 0, 0, 0), item("b", Some("ring"), 1, 0, 0, 0)];
        assert!(!ui.eq_on_items);

        ui.switch_equipment_column(true);
        assert!(ui.eq_on_items);
        ui.move_equipment_selection(false, true);
        assert_eq!(ui.eq_selected, 1);
        ui.move_equipment_selection(false, true); // 2 itens: dá a volta
        assert_eq!(ui.eq_selected, 0);

        ui.switch_equipment_column(false);
        ui.move_equipment_selection(false, true);
        ui.move_equipment_selection(false, true);
        assert_eq!(ui.eq_selected, 2); // terceiro espaço: botas
    }

    #[test]
    fn previsao_dos_atributos_ao_equipar_ou_remover() {
        let sword = item("espada", Some("weapon_r"), 1, 3, 0, 0);
        let dagger = item("adaga", Some("weapon_r"), 1, 1, 0, 3);
        let equipment = vec![("weapon_r".to_string(), sword.clone())];

        // Com a adaga selecionada no lugar da espada: -2 física, +3 habilidade
        let delta = equipment_delta(true, 0, &equipment, &[dagger.clone()]);
        assert_eq!(delta.physical, -2);
        assert_eq!(delta.ability, 3);
        assert_eq!(delta.item_level, 0);

        // Com o espaço da arma selecionado (remover): perde tudo da espada
        let slot = SLOTS.iter().position(|(k, _)| *k == "weapon_r").unwrap();
        let delta = equipment_delta(false, slot, &equipment, &[]);
        assert_eq!(delta.physical, -3);
        assert_eq!(delta.item_level, -1);

        // Item para um espaço vazio: soma tudo
        let ring = item("anel", Some("ring"), 1, 0, 2, 0);
        let delta = equipment_delta(true, 0, &equipment, &[ring]);
        assert_eq!(delta.mental, 2);

        // Nada selecionado: sem mudança
        assert_eq!(equipment_delta(true, 5, &equipment, &[]), ItemStats::default());
    }

    #[test]
    fn navegacao_na_grade_de_slots() {
        let mut ui = Ui::new();
        assert_eq!(ui.slots.len(), 8);
        assert_eq!(ui.slot_selected, 0);

        ui.move_slot_selection(false, false, true, false); // esquerda no início: não sai
        assert_eq!(ui.slot_selected, 0);
        ui.move_slot_selection(false, false, false, true); // direita
        assert_eq!(ui.slot_selected, 1);
        ui.move_slot_selection(false, false, false, true); // fim da linha: não sai
        assert_eq!(ui.slot_selected, 1);
        ui.move_slot_selection(false, true, false, false); // desce uma linha
        assert_eq!(ui.slot_selected, 3);
        ui.move_slot_selection(true, false, false, false); // sobe
        assert_eq!(ui.slot_selected, 1);
        ui.move_slot_selection(false, true, false, false);
        ui.move_slot_selection(false, true, false, false);
        ui.move_slot_selection(false, true, false, false); // última linha: não desce mais
        assert_eq!(ui.slot_selected, 7);
        ui.move_slot_selection(false, false, true, false);
        assert_eq!(ui.slot_selected, 6);
    }

    #[test]
    fn formata_tempo_de_jogo() {
        assert_eq!(format_time(0.0), "00:00:00");
        assert_eq!(format_time(65.9), "00:01:05");
        assert_eq!(format_time(3723.0), "01:02:03");
        assert_eq!(format_time(-5.0), "00:00:00");
    }
}
