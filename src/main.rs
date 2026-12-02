//! Reino Pixel — RPG de aventura 2D em pixel art com câmera de cima para baixo.
//!
//! Execute com `cargo run`. Controles: WASD/setas movem, E fala e usa itens,
//! Enter/Esc abre o menu. O progresso fica salvo em `saves/slot_N.db` (um
//! banco SQLite por slot de salvamento).

mod camera;
mod combat;
mod db;
mod enemy;
mod map;
mod npc;
mod player;
mod race;
mod settings;
mod sprites;
mod title;
mod ui;

use camera::Camera;
use combat::{heal_amount, Battle, Outcome};
use db::{slot_label, Db, ItemStats, SLOTS};
use enemy::{essence_bonus, essence_rank, essence_title, Enemy};
use macroquad::prelude::*;
use map::{Map, Tile, TILE};
use npc::{Npc, NpcAction, QuestState, SANTO_KEY, SANTO_REMOVAL_PRICE};
use player::{hits, Player};
use race::{draw_selection, move_selection, race, RACES};
use settings::Settings;
use sprites::Textures;
use title::{Title, TitleAction};
use ui::{
    draw_text_bottom, draw_text_centered, draw_text_top, draw_text_vcenter, panel, EssenceMode,
    EssenceRow, Screen, SlotMode, Ui,
};
use std::path::{Path, PathBuf};

/// Pasta com os arquivos de salvamento (um banco por slot) e as configurações.
pub(crate) const SAVE_DIR: &str = "saves";
/// Quantidade de slots de salvamento.
const SLOT_COUNT: usize = 8;
/// Banco da versão antiga, quando havia um save único.
const LEGACY_DB_FILE: &str = "reino_pixel.db";
/// Intervalo, em segundos, entre os salvamentos automáticos.
const AUTOSAVE_INTERVAL: f32 = 3.0;

/// Caminho do arquivo de um slot.
fn slot_path(slot: usize) -> PathBuf {
    Path::new(SAVE_DIR).join(format!("slot_{}.db", slot))
}

/// Cria a pasta de saves e leva o banco antigo (save único) para o slot 1.
fn prepare_save_dir() -> std::io::Result<()> {
    std::fs::create_dir_all(SAVE_DIR)?;
    let legacy = Path::new(LEGACY_DB_FILE);
    let slot1 = slot_path(1);
    if legacy.exists() && !slot1.exists() {
        // Renomear pode falhar se o arquivo estiver aberto; nesse caso copia
        if std::fs::rename(legacy, &slot1).is_err() {
            std::fs::copy(legacy, &slot1)?;
        }
    }
    Ok(())
}

/// Slot com o salvamento mais recente, pela data de modificação do arquivo.
fn latest_slot() -> Option<usize> {
    let mut best: Option<(std::time::SystemTime, usize)> = None;
    for slot in 1..=SLOT_COUNT {
        let Ok(meta) = std::fs::metadata(slot_path(slot)) else {
            continue;
        };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if best.map_or(true, |(time, _)| modified > time) {
            best = Some((modified, slot));
        }
    }
    best.map(|(_, slot)| slot)
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Reino Pixel".to_string(),
        window_width: 960,
        window_height: 540,
        // Renderiza na resolução real do monitor: texto nítido em telas com escala
        high_dpi: true,
        ..Default::default()
    }
}

struct Coin {
    x: f32,
    y: f32,
    tile_x: i64,
    tile_y: i64,
    taken: bool,
    phase: f32,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    color: Color,
}

/// Coisas desenhadas por cima do chão, ordenadas pela posição dos pés.
enum Item {
    Object(f32, f32, Tile),
    Player,
    Npc(usize),
    Enemy(usize),
    Coin(usize),
}

/// Onde o jogo está: na tela de título ou dentro de uma partida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Title,
    Playing,
}

struct Game {
    map: Map,
    db: Db,
    /// Slot de salvamento em uso (1..=SLOT_COUNT).
    slot: usize,
    player: Player,
    npcs: Vec<Npc>,
    enemies: Vec<Enemy>,
    /// Combate em andamento (o mundo fica pausado).
    battle: Option<Battle>,
    /// Escurecimento da tela nas transições (1 = totalmente escuro).
    fade: f32,
    /// Tela cheia ativada (F11 ou pelas configurações).
    fullscreen: bool,
    mode: Mode,
    title: Title,
    settings: Settings,
    /// Slot escolhido para um jogo novo, aguardando a escolha da raça.
    pending_new_slot: Option<usize>,
    /// Raça a usar quando o personagem for criado.
    new_race: String,
    /// NPC com o qual o jogador está conversando, se houver.
    talking_to: Option<usize>,
    camera: Camera,
    coins: Vec<Coin>,
    particles: Vec<Particle>,
    ui: Ui,
    /// Aviso flutuante (mensagem, segundos restantes).
    toast: Option<(String, f32)>,
    time: f32,
    autosave_timer: f32,
}

impl Game {
    fn new(db: Db, slot: usize, settings: Settings) -> Self {
        let map = Map::new();
        let player = Player::new(map.player_start.0, map.player_start.1);
        let mut game = Game {
            map,
            db,
            slot,
            player,
            npcs: Vec::new(),
            enemies: Vec::new(),
            battle: None,
            fade: 0.0,
            fullscreen: settings.fullscreen,
            mode: Mode::Title,
            title: Title::new(),
            settings,
            pending_new_slot: None,
            new_race: "humano".to_string(),
            talking_to: None,
            camera: Camera::new(),
            coins: Vec::new(),
            particles: Vec::new(),
            ui: Ui::new(),
            toast: None,
            time: 0.0,
            autosave_timer: 0.0,
        };
        game.load_state();
        game
    }

    /// Reconstrói personagem, NPCs, moedas e inimigos a partir do banco do
    /// slot atual. Usado ao abrir o jogo e ao carregar outro slot.
    fn load_state(&mut self) {
        let (start_x, start_y) = self.map.player_start;

        // Personagem: carrega do banco ou cria um novo na posição do mapa
        let loaded = self.db.load_player().unwrap_or_else(|e| {
            eprintln!("erro ao ler o personagem: {}", e);
            None
        });
        self.player = match loaded {
            Some(save) => Player::from_save(save),
            None => {
                let player = Player::with_race(start_x, start_y, &self.new_race);
                if let Err(e) = self.db.save_player(&player.to_save()) {
                    eprintln!("erro ao salvar o personagem: {}", e);
                }
                // Kit inicial do aventureiro
                for (key, quantity) in db::STARTER_KIT {
                    if let Err(e) = self.db.give_item(key, *quantity) {
                        eprintln!("erro ao dar o item {}: {}", key, e);
                    }
                }
                player
            }
        };

        // Atributos que vêm dos itens equipados
        let equipment = self.db.load_equipment().unwrap_or_else(|e| {
            eprintln!("erro ao ler o equipamento: {}", e);
            Vec::new()
        });
        self.player.loadout = ItemStats::sum(equipment.iter().map(|(_, item)| item));
        // Bônus permanentes das essências equipadas
        self.player.equipped_essences = self.db.load_equipped_essences().unwrap_or_else(|e| {
            eprintln!("erro ao ler as essências equipadas: {}", e);
            Vec::new()
        });
        if self.player.stats.hp > self.player.max_hp() {
            self.player.stats.hp = self.player.max_hp();
        }

        // NPCs: carrega do banco ou cadastra os da vila na primeira vez
        let saved = self.db.load_npcs().unwrap_or_else(|e| {
            eprintln!("erro ao ler os NPCs: {}", e);
            Vec::new()
        });
        self.npcs = saved.into_iter().map(Npc::from_save).collect();
        for (key, name, tx, ty) in [
            ("vo_bento", "Vô Bento", self.map.npc_pos.0, self.map.npc_pos.1),
            (SANTO_KEY, "Santo Anselmo", 30, 9),
        ] {
            if self.npcs.iter().any(|npc| npc.key == key) {
                continue;
            }
            let npc = Npc::new(key.to_string(), name.to_string(), tx, ty);
            if let Err(e) = self.db.save_npc(&npc.to_save()) {
                eprintln!("erro ao salvar o NPC {}: {}", key, e);
            }
            self.npcs.push(npc);
        }

        // Moedas: as já coletadas não reaparecem
        let collected = self.db.collected_coins().unwrap_or_else(|e| {
            eprintln!("erro ao ler as moedas: {}", e);
            Vec::new()
        });
        self.coins = self
            .map
            .coins
            .iter()
            .enumerate()
            .map(|(i, &(tx, ty))| Coin {
                x: tx as f32 * TILE + 8.0,
                y: ty as f32 * TILE + 8.0,
                tile_x: tx as i64,
                tile_y: ty as i64,
                taken: collected.contains(&(tx as i64, ty as i64)),
                phase: i as f32 * 0.9,
            })
            .collect();

        // Inimigos da vila voltam ao ponto inicial
        self.enemies = vec![Enemy::slime(30, 16)];
        self.particles.clear();
        self.talking_to = None;
        self.battle = None;
        self.camera
            .snap(self.player.center(), self.map.width_px(), self.map.height_px());
    }

    // ------------------------------------------------------------------
    // Slots de salvamento
    // ------------------------------------------------------------------

    /// Resumo dos 8 slots, lendo os arquivos sem mantê-los abertos.
    fn read_slots(&self) -> Vec<Option<db::SlotInfo>> {
        (1..=SLOT_COUNT)
            .map(|n| db::slot_info(&slot_path(n).to_string_lossy()))
            .collect()
    }

    fn open_slots(&mut self, mode: SlotMode) {
        self.ui.slots = self.read_slots();
        self.ui.slots_mode = mode;
        self.ui.slot_selected = self.slot - 1;
        self.ui.open(Screen::Slots);
    }

    /// Ação sobre o slot marcado, pedindo confirmação quando destrutiva.
    fn choose_slot(&mut self) {
        let n = self.ui.slot_selected + 1;
        let occupied = self.ui.slots[self.ui.slot_selected].is_some();
        match self.ui.slots_mode {
            SlotMode::Save if occupied => {
                self.ui.slot_confirm = true;
                self.ui.slot_status = Some(format!("Sobrescrever o slot {}?", n));
            }
            SlotMode::Save => self.save_to_slot(n),
            SlotMode::Load if !occupied => {
                self.ui.slot_status = Some(format!("O slot {} está vazio.", n));
            }
            SlotMode::Load => {
                self.ui.slot_confirm = true;
                self.ui.slot_status = Some(format!(
                    "Carregar o slot {}? O progresso não salvo será perdido.",
                    n
                ));
            }
            SlotMode::New if occupied => {
                self.ui.slot_confirm = true;
                self.ui.slot_status = Some(format!(
                    "Apagar o slot {} e começar um jogo novo?",
                    n
                ));
            }
            SlotMode::New => self.new_game_in(n),
        }
    }

    fn confirm_slot(&mut self) {
        self.ui.slot_confirm = false;
        let n = self.ui.slot_selected + 1;
        match self.ui.slots_mode {
            SlotMode::Save => self.save_to_slot(n),
            SlotMode::Load => self.load_slot(n),
            SlotMode::New => self.new_game_in(n),
        }
    }

    /// Salva o jogo no slot `n`. Salvando em outro slot, o jogo passa a morar
    /// nele (o autosave continua lá).
    fn save_to_slot(&mut self, n: usize) {
        self.save();
        if n != self.slot {
            let target = slot_path(n);
            if target.exists() {
                if let Err(e) = std::fs::remove_file(&target) {
                    eprintln!("erro ao apagar o save antigo do slot {}: {}", n, e);
                }
            }
            let path = target.to_string_lossy().to_string();
            if let Err(e) = self.db.backup_to(&path) {
                self.ui.slot_status = Some("Não foi possível salvar neste slot.".to_string());
                eprintln!("erro ao copiar o save: {}", e);
                return;
            }
            match Db::open(&path) {
                Ok(db) => {
                    self.db = db;
                    self.slot = n;
                }
                Err(e) => {
                    self.ui.slot_status = Some("Não foi possível abrir o slot.".to_string());
                    eprintln!("erro ao abrir o slot {}: {}", n, e);
                    return;
                }
            }
        }
        self.ui.slots = self.read_slots();
        self.ui.slot_status = Some(format!("Salvo no slot {}.", n));
    }

    /// Carrega o slot `n`, substituindo o estado atual.
    fn load_slot(&mut self, n: usize) {
        let path = slot_path(n).to_string_lossy().to_string();
        match Db::open(&path) {
            Ok(db) => {
                self.db = db;
                self.slot = n;
            }
            Err(e) => {
                self.ui.slot_status = Some("Não foi possível carregar o slot.".to_string());
                eprintln!("erro ao carregar o slot {}: {}", n, e);
                return;
            }
        }
        self.load_state();
        self.fade = 1.0;
        self.mode = Mode::Playing;
        self.ui.close();
        self.toast = Some((format!("Slot {} carregado.", n), 2.5));
    }

    /// Começa um jogo novo no slot `n`: antes, o jogador escolhe a raça.
    fn new_game_in(&mut self, n: usize) {
        self.pending_new_slot = Some(n);
        self.ui.open(Screen::Race);
    }

    /// Cria o jogo novo com a raça escolhida no slot pendente.
    fn create_new_game(&mut self, race_key: &str) {
        let Some(n) = self.pending_new_slot.take() else {
            return;
        };
        let path = slot_path(n).to_string_lossy().to_string();
        match Db::open(&path) {
            Ok(db) => {
                self.db = db;
                self.slot = n;
            }
            Err(e) => {
                self.ui.race_question = None;
                eprintln!("erro ao abrir o slot {}: {}", n, e);
                return;
            }
        }
        if let Err(e) = self.db.reset() {
            eprintln!("erro ao limpar o slot {}: {}", n, e);
        }
        self.new_race = race_key.to_string();
        self.load_state();
        self.fade = 1.0;
        self.mode = Mode::Playing;
        self.ui.close();
        let name = race(race_key).map(|r| r.name).unwrap_or("???");
        self.toast = Some((format!("{} no slot {}.", name, n), 2.5));
    }

    /// Entrada da tela de escolha de raça.
    fn update_race_screen(&mut self, up: bool, down: bool, left: bool, right: bool, confirm: bool, back: bool) {
        if self.ui.race_question.is_some() {
            if back {
                self.ui.race_question = None;
            } else if confirm {
                let key = RACES[self.ui.race_selected].key;
                self.create_new_game(key);
            }
            return;
        }
        if back {
            // Desiste do jogo novo e volta de onde veio
            self.pending_new_slot = None;
            if self.mode == Mode::Title {
                self.ui.close();
            } else {
                self.ui.open(Screen::Menu);
            }
            return;
        }
        if up || down || left || right {
            self.ui.race_selected = move_selection(self.ui.race_selected, up, down, left, right);
        }
        if confirm {
            let def = &RACES[self.ui.race_selected];
            if def.locked {
                self.ui.race_question = Some("??? ainda não está disponível.".to_string());
                return;
            }
            self.ui.race_question = Some(format!(
                "Começar como {}? A raça define seus atributos e nunca poderá ser mudada.",
                def.name
            ));
        }
    }

    /// Salva a situação atual do personagem.
    fn save(&self) {
        if let Err(e) = self.db.save_player(&self.player.to_save()) {
            eprintln!("erro ao salvar: {}", e);
        }
    }

    /// Alterna entre janela e tela cheia (e guarda a preferência).
    fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        set_fullscreen(self.fullscreen);
        self.settings.fullscreen = self.fullscreen;
        self.settings.save();
        if self.ui.screen == Some(Screen::Menu) {
            let msg = if self.fullscreen { "Tela cheia ativada." } else { "Modo janela." };
            self.ui.status = Some(msg.to_string());
        }
    }

    fn update(&mut self, dt: f32) {
        self.time += dt;
        self.fade = (self.fade - dt * 2.5).max(0.0);

        // Tela cheia pode ser alternada a qualquer momento
        if is_key_pressed(KeyCode::F11) {
            self.toggle_fullscreen();
        }

        // Aviso flutuante some sozinho
        if let Some(toast) = self.toast.as_mut() {
            toast.1 -= dt;
        }
        if matches!(&self.toast, Some((_, t)) if *t <= 0.0) {
            self.toast = None;
        }

        let up = is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W);
        let down = is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S);
        let left = is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A);
        let right = is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D);
        let confirm = is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Space);
        let back = is_key_pressed(KeyCode::Escape);
        let open_menu = is_key_pressed(KeyCode::Enter);

        // Combate em andamento: o mundo fica parado
        if let Some(battle) = &mut self.battle {
            battle.update(dt, &mut self.player);
            let choose = confirm || open_menu;
            if battle.result.is_some() {
                if battle.prompt_key.is_some() {
                    // Decisão sobre a essência que dropou: Enter equipa (para
                    // sempre), Esc guarda na coleção.
                    if choose || back {
                        let equip = choose;
                        let key = battle.prompt_key.take().unwrap_or_default();
                        if equip {
                            if let Err(e) = self.db.equip_essence(&key) {
                                eprintln!("erro ao equipar a essência: {}", e);
                            }
                            // Atualiza os bônus do personagem direto (o método
                            // pegaria o self inteiro enquanto o combate está emprestado)
                            self.player.equipped_essences = self
                                .db
                                .load_equipped_essences()
                                .unwrap_or_default();
                            if self.player.stats.hp > self.player.max_hp() {
                                self.player.stats.hp = self.player.max_hp();
                            }
                            // O efeito só agora é revelado ao jogador
                            let bonus = essence_bonus(&key).describe();
                            battle.prompt_status =
                                Some(format!("{} equipada: {}.", essence_title(&key), bonus));
                        } else {
                            battle.prompt_status = Some(
                                "Guardada na coleção. Poderá equipar depois; remover custa caro."
                                    .to_string(),
                            );
                        }
                    }
                } else if choose || back {
                    self.end_battle();
                }
            } else if !battle.is_busy() {
                battle.move_selection(up, down);
                if back {
                    battle.back();
                } else if choose {
                    battle.choose(&mut self.player, &mut self.db);
                }
            }
            return;
        }

        // Com uma tela aberta o jogo fica pausado
        if self.ui.is_open() {
            self.update_ui(up, down, left, right, confirm || open_menu, back);
            return;
        }

        // Tela de título: o mundo ainda não está em jogo
        if self.mode == Mode::Title {
            let choose = confirm || open_menu;
            let any_key = choose || back || up || down || left || right;
            self.update_title(dt, up, down, choose, back, any_key);
            return;
        }

        self.player.stats.playtime += dt;

        // Inimigos vagam pelo mapa (mesmo durante um diálogo)
        for enemy in self.enemies.iter_mut() {
            enemy.update(dt, &self.map);
        }

        if let Some(i) = self.talking_to {
            // Durante o diálogo o jogador fica parado
            if confirm {
                let has_equipped = !self.player.equipped_essences.is_empty();
                let npc = &mut self.npcs[i];
                let action = npc.advance();
                let key = npc.key.clone();
                if !npc.is_talking() {
                    self.talking_to = None;
                }
                if let Some(action) = action {
                    match action {
                        NpcAction::Quest(state) => {
                            if let Err(e) = self.db.set_quest_state(&key, state) {
                                eprintln!("erro ao salvar a missão: {}", e);
                            }
                            if state == QuestState::Completed {
                                self.give_quest_reward();
                            }
                        }
                        NpcAction::RemoveEssence => {
                            if has_equipped {
                                self.open_essences(EssenceMode::Remove);
                            }
                        }
                    }
                }
            }
        } else {
            let obstacles: Vec<Rect> = self.npcs.iter().map(|n| n.rect()).collect();
            self.player.update(dt, &self.map, &obstacles);

            // Começa uma conversa com o NPC mais próximo
            if confirm {
                let total = self.coins.len();
                let has_equipped = !self.player.equipped_essences.is_empty();
                if let Some(i) = self.npcs.iter().position(|n| n.near(&self.player)) {
                    self.npcs[i].open(self.player.coins, total, has_equipped);
                    self.talking_to = Some(i);
                }
            }

            // Coleta de moedas
            let player_rect = self.player.rect();
            for coin in self.coins.iter_mut() {
                if coin.taken {
                    continue;
                }
                let bob = (self.time * 3.0 + coin.phase).sin() * 2.0;
                let coin_rect = Rect::new(coin.x - 5.0, coin.y - 5.0 + bob, 10.0, 10.0);
                if player_rect.overlaps(&coin_rect) {
                    coin.taken = true;
                    self.player.coins += 1;
                    let (cx, cy) = (coin.x, coin.y);
                    let (tx, ty) = (coin.tile_x, coin.tile_y);
                    for k in 0..8 {
                        let angle = k as f32 * std::f32::consts::TAU / 8.0;
                        self.particles.push(Particle {
                            x: cx,
                            y: cy,
                            vx: angle.cos() * 45.0,
                            vy: angle.sin() * 45.0 - 25.0,
                            life: 0.5,
                            color: Color::from_rgba(0xff, 0xe4, 0x80, 255),
                        });
                    }
                    if let Err(e) = self.db.collect_coin(tx, ty, &self.player.to_save()) {
                        eprintln!("erro ao salvar a moeda: {}", e);
                    }
                }
            }

            // Encostar em um inimigo inicia um combate
            let player_rect = self.player.rect();
            let target = self.enemies.iter().position(|e| {
                e.alive && !e.engaged && e.cooldown <= 0.0 && hits(&e.rect(), &player_rect)
            });
            if let Some(i) = target {
                self.start_battle(i);
                return;
            }
        }

        // Partículas
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 140.0 * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        self.camera.update(
            self.player.center(),
            self.map.width_px(),
            self.map.height_px(),
            dt,
        );

        // Salvamento automático periódico
        self.autosave_timer += dt;
        if self.autosave_timer >= AUTOSAVE_INTERVAL {
            self.autosave_timer = 0.0;
            self.save();
        }

        if open_menu || back {
            self.ui.open(Screen::Menu);
        }
    }

    /// Recompensa por concluir a missão do Vô Bento.
    fn give_quest_reward(&mut self) {
        let name = self
            .db
            .item_name(db::QUEST_REWARD)
            .ok()
            .flatten()
            .unwrap_or_else(|| db::QUEST_REWARD.to_string());
        if let Err(e) = self.db.give_item(db::QUEST_REWARD, 1) {
            eprintln!("erro ao dar a recompensa: {}", e);
            return;
        }
        self.toast = Some((format!("Recebeu: {}", name), 3.0));
    }

    fn start_battle(&mut self, index: usize) {
        let kind = self.enemies[index].kind;
        self.enemies[index].engaged = true;
        self.battle = Some(Battle::new(kind));
        self.fade = 1.0;
    }

    /// Fecha o combate, acerta o inimigo no mapa e salva o progresso.
    fn end_battle(&mut self) {
        let Some(battle) = self.battle.take() else {
            return;
        };
        let outcome = battle.result.unwrap_or(Outcome::Fled);
        for enemy in self.enemies.iter_mut() {
            if enemy.kind.key != battle.kind.key {
                continue;
            }
            match outcome {
                Outcome::Victory => enemy.defeat(),
                _ => enemy.release(),
            }
        }
        if outcome == Outcome::Defeat {
            // Acorda na vila com a vida cheia
            let (tx, ty) = self.map.player_start;
            self.player.x = tx as f32 * TILE;
            self.player.y = ty as f32 * TILE;
            self.player.stats.hp = self.player.stats.max_hp;
            self.camera
                .snap(self.player.center(), self.map.width_px(), self.map.height_px());
        }
        self.save();
        self.fade = 1.0;
    }

    /// Entrada das telas de menu, inventário e personagem.
    fn update_ui(&mut self, up: bool, down: bool, left: bool, right: bool, confirm: bool, back: bool) {
        match self.ui.screen {
            Some(Screen::Menu) => {
                self.ui.move_selection(up, down, ui::MENU_OPTIONS.len());
                if back {
                    self.ui.close();
                } else if confirm {
                    match self.ui.selected {
                        0 => self.open_slots(SlotMode::Save),
                        1 => self.open_slots(SlotMode::Load),
                        2 => self.open_slots(SlotMode::New),
                        3 => {
                            self.ui.inventory = self.db.load_inventory().unwrap_or_else(|e| {
                                eprintln!("erro ao ler o inventário: {}", e);
                                Vec::new()
                            });
                            self.ui.open(Screen::Inventory);
                        }
                        4 => self.open_character(),
                        5 => self.open_essences(EssenceMode::Equip),
                        6 => self.open_settings(),
                        _ => {
                            self.save();
                            std::process::exit(0);
                        }
                    }
                }
            }
            Some(Screen::Essences) => {
                if self.ui.essence_question.is_some() {
                    if back {
                        self.ui.essence_question = None;
                    } else if confirm {
                        self.confirm_essence();
                    }
                    return;
                }
                if back {
                    match self.ui.essence_mode {
                        EssenceMode::Equip => self.ui.open(Screen::Menu),
                        EssenceMode::Remove => self.ui.close(),
                    }
                    return;
                }
                if up || down {
                    self.ui.move_essence_selection(up, down);
                }
                if confirm {
                    self.choose_essence();
                }
            }
            Some(Screen::Slots) => {
                if self.ui.slot_confirm {
                    if back {
                        self.ui.slot_confirm = false;
                        self.ui.slot_status = None;
                    } else if confirm {
                        self.confirm_slot();
                    }
                    return;
                }
                if back {
                    // Do título, volta para ele; do jogo, para o menu
                    if self.mode == Mode::Title {
                        self.ui.close();
                    } else {
                        self.ui.open(Screen::Menu);
                    }
                    return;
                }
                if up || down || left || right {
                    self.ui.move_slot_selection(up, down, left, right);
                }
                if confirm {
                    self.choose_slot();
                }
            }
            Some(Screen::Settings) => {
                self.ui.move_selection(up, down, ui::SETTINGS_OPTIONS.len());
                if back {
                    self.close_settings();
                } else if confirm {
                    match self.ui.selected {
                        0 => self.toggle_fullscreen(),
                        _ => self.close_settings(),
                    }
                }
            }
            Some(Screen::Race) => {
                self.update_race_screen(up, down, left, right, confirm, back);
            }
            Some(Screen::Inventory) => {
                let len = self.ui.inventory.len();
                self.ui.move_selection(up, down, len);
                if back {
                    self.ui.open(Screen::Menu);
                } else if confirm {
                    self.use_selected_item();
                }
            }
            Some(Screen::Character) => {
                if back {
                    self.ui.open(Screen::Menu);
                    return;
                }
                // A/D ou setas laterais trocam entre os espaços e a mochila
                if right && !self.ui.eq_on_items {
                    self.ui.switch_equipment_column(true);
                } else if left && self.ui.eq_on_items {
                    self.ui.switch_equipment_column(false);
                }
                if up || down {
                    self.ui.move_equipment_selection(up, down);
                }
                if confirm {
                    if self.ui.eq_on_items {
                        self.equip_selected();
                    } else {
                        self.unequip_selected();
                    }
                }
            }
            None => {}
        }
    }

    /// Abre a ficha com o equipamento e os itens equipáveis carregados do banco.
    fn open_character(&mut self) {
        self.reload_equipment();
        self.ui.open(Screen::Character);
    }

    fn open_settings(&mut self) {
        self.ui.open(Screen::Settings);
    }

    fn close_settings(&mut self) {
        if self.mode == Mode::Title {
            self.ui.close();
        } else {
            self.ui.open(Screen::Menu);
        }
    }

    /// Entrada da tela de título.
    fn update_title(&mut self, dt: f32, up: bool, down: bool, confirm: bool, back: bool, any_key: bool) {
        match self.title.update(dt, up, down, confirm, back, any_key) {
            Some(TitleAction::Load) => self.open_slots(SlotMode::Load),
            Some(TitleAction::New) => self.open_slots(SlotMode::New),
            Some(TitleAction::Settings) => self.open_settings(),
            Some(TitleAction::Quit) => std::process::exit(0),
            None => {}
        }
    }

    /// Recarrega o equipamento do banco e atualiza os atributos do personagem.
    fn reload_equipment(&mut self) {
        self.ui.equipment = self.db.load_equipment().unwrap_or_else(|e| {
            eprintln!("erro ao ler o equipamento: {}", e);
            Vec::new()
        });
        self.ui.eq_items = self
            .db
            .load_inventory()
            .unwrap_or_else(|e| {
                eprintln!("erro ao ler o inventário: {}", e);
                Vec::new()
            })
            .into_iter()
            .filter(|item| item.slot.is_some())
            .collect();
        self.player.loadout = ItemStats::sum(self.ui.equipment.iter().map(|(_, item)| item));
    }

    /// Equipa o item selecionado na mochila no espaço próprio dele.
    fn equip_selected(&mut self) {
        let Some(item) = self.ui.eq_items.get(self.ui.eq_selected).cloned() else {
            return;
        };
        let Some(slot) = item.slot.clone() else {
            return;
        };
        if let Err(e) = self.db.equip(&slot, &item.key) {
            eprintln!("erro ao equipar: {}", e);
            return;
        }
        self.reload_equipment();
        self.ui.eq_selected = self
            .ui
            .eq_selected
            .min(self.ui.eq_items.len().saturating_sub(1));
        self.ui.eq_status = Some(format!("Equipou {} em {}.", item.name, slot_label(&slot)));
    }

    /// Esvazia o espaço selecionado (o item volta para a mochila).
    fn unequip_selected(&mut self) {
        let Some((slot, label)) = SLOTS.get(self.ui.eq_selected) else {
            return;
        };
        let Some((_, current)) = self.ui.equipment.iter().find(|(s, _)| s == slot) else {
            self.ui.eq_status = Some(format!("{} já está vazio.", label));
            return;
        };
        let name = current.name.clone();
        if let Err(e) = self.db.unequip(slot) {
            eprintln!("erro ao desequipar: {}", e);
            return;
        }
        self.reload_equipment();
        self.ui.eq_status = Some(format!("Removeu {} de {}.", name, label));
    }

    // ------------------------------------------------------------------
    // Essências: bônus permanente, equipar pelo acervo, remover só pelo Santo
    // ------------------------------------------------------------------

    /// Linhas da tela de essências: no modo Equipar, todo o acervo; no modo
    /// Ritual, só as equipadas.
    fn read_essence_rows(&self, mode: EssenceMode) -> Vec<EssenceRow> {
        let equipped = self.db.load_equipped_essences().unwrap_or_default();
        self.db
            .load_essences()
            .unwrap_or_default()
            .into_iter()
            .filter(|(key, _)| mode == EssenceMode::Equip || equipped.iter().any(|k| k == key))
            .map(|(key, count)| EssenceRow {
                equipped: equipped.iter().any(|k| *k == key),
                name: essence_title(&key).to_string(),
                rank: essence_rank(count),
                count,
                bonus: essence_bonus(&key).describe(),
                key,
            })
            .collect()
    }

    fn open_essences(&mut self, mode: EssenceMode) {
        self.ui.essence_rows = self.read_essence_rows(mode);
        self.ui.essence_mode = mode;
        self.ui.open(Screen::Essences);
    }

    /// Atualiza a lista de essências equipadas do personagem.
    fn refresh_essences(&mut self) {
        self.player.equipped_essences = self
            .db
            .load_equipped_essences()
            .unwrap_or_else(|e| {
                eprintln!("erro ao ler as essências equipadas: {}", e);
                Vec::new()
            });
        if self.player.stats.hp > self.player.max_hp() {
            self.player.stats.hp = self.player.max_hp();
        }
    }

    /// Ação sobre a essência marcada, pedindo confirmação (as duas são
    /// definitivas: equipar só se desfaz pelo Santo; remover perde o bônus).
    fn choose_essence(&mut self) {
        let Some(row) = self.ui.essence_rows.get(self.ui.essence_selected).cloned() else {
            return;
        };
        match self.ui.essence_mode {
            EssenceMode::Equip => {
                if row.equipped {
                    self.ui.essence_status =
                        Some("Já equipada. Só um Santo remove uma essência.".to_string());
                    return;
                }
                // Sem revelar o bônus: a escolha é às cegas
                self.ui.essence_question = Some(format!(
                    "Equipar a {}? O efeito só será revelado ao equipar, e só um Santo remove ({} moedas).",
                    row.name, SANTO_REMOVAL_PRICE
                ));
            }
            EssenceMode::Remove => {
                if (self.player.coins as i64) < SANTO_REMOVAL_PRICE {
                    self.ui.essence_status = Some(format!(
                        "Moedas insuficientes: o ritual custa {}.",
                        SANTO_REMOVAL_PRICE
                    ));
                    return;
                }
                self.ui.essence_question = Some(format!(
                    "Pagar {} moedas para remover a {}? O bônus ({}) será perdido para sempre.",
                    SANTO_REMOVAL_PRICE, row.name, row.bonus
                ));
            }
        }
    }

    fn confirm_essence(&mut self) {
        self.ui.essence_question = None;
        let Some(row) = self.ui.essence_rows.get(self.ui.essence_selected).cloned() else {
            return;
        };
        match self.ui.essence_mode {
            EssenceMode::Equip => {
                if let Err(e) = self.db.equip_essence(&row.key) {
                    eprintln!("erro ao equipar a essência: {}", e);
                    self.ui.essence_status = Some("Não foi possível equipar.".to_string());
                    return;
                }
                self.refresh_essences();
                // Agora sim o efeito é revelado
                let bonus = essence_bonus(&row.key).describe();
                self.ui.essence_status =
                    Some(format!("{} equipada: {}.", row.name, bonus));
            }
            EssenceMode::Remove => {
                if (self.player.coins as i64) < SANTO_REMOVAL_PRICE {
                    self.ui.essence_status = Some(format!(
                        "Moedas insuficientes: o ritual custa {}.",
                        SANTO_REMOVAL_PRICE
                    ));
                    return;
                }
                self.player.coins -= SANTO_REMOVAL_PRICE as usize;
                if let Err(e) = self.db.unequip_essence(&row.key) {
                    eprintln!("erro ao remover a essência: {}", e);
                    self.player.coins += SANTO_REMOVAL_PRICE as usize;
                    self.ui.essence_status = Some("O ritual falhou.".to_string());
                    return;
                }
                self.refresh_essences();
                self.save();
                self.ui.essence_status = Some(format!(
                    "{} removida. Você se sente mais leve... e mais pobre.",
                    row.name
                ));
            }
        }
        self.ui.essence_rows = self.read_essence_rows(self.ui.essence_mode);
        self.ui.essence_selected = self
            .ui
            .essence_selected
            .min(self.ui.essence_rows.len().saturating_sub(1));
    }

    /// Usa o item selecionado no inventário (por enquanto só consumíveis curam).
    fn use_selected_item(&mut self) {
        let Some(item) = self.ui.inventory.get(self.ui.selected).cloned() else {
            return;
        };
        if item.kind != "consumable" {
            self.ui.status = Some("Este item não pode ser usado agora.".to_string());
            return;
        }
        let Some(heal) = heal_amount(item.effect.as_deref()) else {
            self.ui.status = Some("Este item não tem efeito.".to_string());
            return;
        };
        if self.player.stats.hp >= self.player.max_hp() {
            self.ui.status = Some("A vida já está cheia.".to_string());
            return;
        }
        let gained = self.player.heal(heal);

        if let Err(e) = self.db.take_item(&item.key) {
            eprintln!("erro ao remover o item: {}", e);
        }
        self.save();
        self.ui.inventory = self.db.load_inventory().unwrap_or_default();
        self.ui.selected = self
            .ui
            .selected
            .min(self.ui.inventory.len().saturating_sub(1));
        self.ui.status = Some(format!("Usou {}. +{} de vida.", item.name, gained));
    }

    /// Desenha o que está por trás da interface: a tela de título ou o mundo.
    fn draw_game(&mut self, tex: &Textures) {
        if self.mode == Mode::Playing {
            self.camera.apply();
            self.draw_world(tex);
        } else {
            let (sw, sh) = (screen_width(), screen_height());
            set_default_camera();
            self.title.draw(sw, sh);
        }
    }

    fn draw_world(&mut self, tex: &Textures) {
        self.map.draw_ground(tex, self.time);

        // Sombras ficam sempre abaixo de tudo
        draw_texture(&tex.shadow, self.player.x, self.player.y + 13.0, WHITE);
        for npc in &self.npcs {
            draw_texture(&tex.shadow, npc.x, npc.y + 13.0, WHITE);
        }
        for enemy in &self.enemies {
            if enemy.alive && !enemy.engaged {
                draw_texture(&tex.shadow, enemy.x, enemy.y + 13.0, WHITE);
            }
        }

        // Reúne tudo que fica por cima do chão e ordena pelos pés (y)
        let mut items: Vec<(f32, Item)> = Vec::new();
        for (x, y, sort_y, tile) in self.map.objects() {
            items.push((sort_y, Item::Object(x, y, tile)));
        }
        items.push((self.player.y + 16.0, Item::Player));
        for (i, npc) in self.npcs.iter().enumerate() {
            items.push((npc.y + 16.0, Item::Npc(i)));
        }
        for (i, enemy) in self.enemies.iter().enumerate() {
            if enemy.alive && !enemy.engaged {
                items.push((enemy.y + 16.0, Item::Enemy(i)));
            }
        }
        for (i, coin) in self.coins.iter().enumerate() {
            if !coin.taken {
                items.push((coin.y + 16.0, Item::Coin(i)));
            }
        }
        items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        for (_, item) in items {
            match item {
                Item::Object(x, y, tile) => self.draw_object(tex, x, y, tile),
                Item::Player => self.player.draw(tex),
                Item::Npc(i) => self.npcs[i].draw(tex),
                Item::Enemy(i) => self.enemies[i].draw(tex),
                Item::Coin(i) => {
                    let coin = &self.coins[i];
                    let frame = ((self.time * 8.0 + coin.phase) as usize) % 4;
                    let bob = (self.time * 3.0 + coin.phase).sin() * 2.0;
                    draw_texture(&tex.coin[frame], coin.x - 8.0, coin.y - 8.0 + bob, WHITE);
                }
            }
        }

        // "!" sobre os NPCs que têm algo a dizer
        let all_coins = self.player.coins == self.coins.len();
        let has_equipped = !self.player.equipped_essences.is_empty();
        for npc in &self.npcs {
            if self.talking_to.is_none()
                && npc.has_news(all_coins, has_equipped)
                && npc.near(&self.player)
            {
                npc.draw_indicator();
            }
        }

        for p in &self.particles {
            draw_rectangle(p.x - 1.0, p.y - 1.0, 2.0, 2.0, p.color);
        }
    }

    fn draw_object(&self, tex: &Textures, x: f32, y: f32, tile: Tile) {
        match tile {
            Tile::Tree => draw_texture(&tex.tree, x, y, WHITE),
            // O arbusto é desenhado um pouco mais abaixo para "assentar" no chão
            Tile::Bush => draw_texture(&tex.bush, x, y + 4.0, WHITE),
            Tile::Rock => draw_texture(&tex.rock, x, y, WHITE),
            Tile::Roof => draw_texture(&tex.roof, x, y, WHITE),
            Tile::Wall => draw_texture(&tex.wall, x, y, WHITE),
            Tile::Door => draw_texture(&tex.door, x, y, WHITE),
            Tile::Window => draw_texture(&tex.window, x, y, WHITE),
            Tile::Fence => draw_texture(&tex.fence, x, y, WHITE),
            _ => {}
        }
    }

    fn draw_ui(&self, tex: &Textures) {
        let (sw, sh) = (screen_width(), screen_height());

        if let Some(battle) = &self.battle {
            battle.draw(tex, &self.player);
        } else if self.ui.is_open() {
            if self.ui.screen == Some(Screen::Race) {
                // Escolha de raça (tem os retratos, por isso fica fora do Ui)
                let (sw, sh) = (screen_width(), screen_height());
                draw_selection(
                    self.ui.race_selected,
                    self.ui.race_question.as_deref(),
                    tex,
                    sw,
                    sh,
                );
            } else {
                // Telas de menu / slots / inventário / personagem por cima de tudo
                // (sem o HUD por trás)
                let (done, total) = self.db.quest_progress().unwrap_or((0, 0));
                let essences = self.db.load_essences().unwrap_or_default();
                self.ui
                    .draw(&self.player, &essences, done, total, self.slot, &self.settings);
            }
        } else if self.mode == Mode::Playing {
            self.draw_hud(tex, sw, sh);
        }

        // Escurecimento das transições (entrada e saída de combate)
        if self.fade > 0.0 {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, self.fade));
        }
    }

    fn draw_hud(&self, tex: &Textures, sw: f32, sh: f32) {
        // Painel de moedas (moeda e texto centralizados na mesma altura)
        let (px, py, pw, ph) = (12.0, 12.0, 150.0, 48.0);
        panel(px, py, pw, ph);
        let coin_frame = ((self.time * 6.0) as usize) % 4;
        draw_texture_ex(
            &tex.coin[coin_frame],
            px + 10.0,
            py + 10.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(28.0, 28.0)),
                ..Default::default()
            },
        );
        let count = format!("{} / {}", self.player.coins, self.coins.len());
        draw_text_vcenter(&count, px + 46.0, py, ph, 24.0, WHITE);

        // Vida no HUD, ao lado do contador de moedas (máximo inclui essências)
        let hp_panel_x = px + pw + 8.0;
        panel(hp_panel_x, py, 150.0, ph);
        let hp_text = format!("Vida  {} / {}", self.player.stats.hp, self.player.max_hp());
        draw_text_vcenter(&hp_text, hp_panel_x + 14.0, py, ph, 20.0, WHITE);

        // Aviso: todas as moedas coletadas, mas a missão ainda não foi entregue
        let all_coins = !self.coins.is_empty() && self.player.coins == self.coins.len();
        let quest_open = self
            .npcs
            .iter()
            .any(|n| n.quest_state == Some(QuestState::InProgress));
        if all_coins && quest_open {
            let (w, h) = (560.0, 100.0);
            let (x, y) = ((sw - w) / 2.0, 64.0);
            panel(x, y, w, h);
            draw_text_centered(
                "Parabéns! Você encontrou todas as moedas!",
                x,
                w,
                y + 22.0,
                24.0,
                Color::from_rgba(0xf2, 0xc9, 0x4c, 255),
            );
            draw_text_centered(
                "Fale com Vô Bento para completar a missão.",
                x,
                w,
                y + 62.0,
                18.0,
                WHITE,
            );
        }

        // Aviso flutuante (ex.: recompensa recebida)
        if let Some((msg, _)) = &self.toast {
            let tw = measure_text(msg, None, 18, 1.0).width;
            let (w, h) = (tw + 32.0, 36.0);
            let (x, y) = ((sw - w) / 2.0, 72.0);
            panel(x, y, w, h);
            draw_text_centered(msg, x, w, y + 8.0, 18.0, Color::from_rgba(0x8e, 0xf0, 0xa0, 255));
        }

        if let Some(i) = self.talking_to {
            self.draw_dialog(sw, sh, &self.npcs[i]);
        }
    }

    fn draw_dialog(&self, sw: f32, sh: f32, npc: &Npc) {
        // Margens iguais (16px) em cima e embaixo; 24px nas laterais
        const PAD: f32 = 24.0;
        let (w, h) = (sw - 40.0, 112.0);
        let (x, y) = (20.0, sh - h - 16.0);
        panel(x, y, w, h);

        draw_text_top(
            &npc.name,
            x + PAD,
            y + 16.0,
            20.0,
            Color::from_rgba(0xf2, 0xc9, 0x4c, 255),
        );
        if let Some(line) = npc.current_line() {
            draw_text_top(line, x + PAD, y + 50.0, 22.0, WHITE);
        }

        let hint = if npc.is_last_line() {
            "E: fechar"
        } else {
            "E: continuar"
        };
        let hint_w = measure_text(hint, None, 16, 1.0).width;
        draw_text_bottom(
            hint,
            x + w - PAD - hint_w,
            y + h - 16.0,
            16.0,
            Color::from_rgba(0xc8, 0xc8, 0xd8, 255),
        );
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    if let Err(e) = prepare_save_dir() {
        eprintln!("aviso: não foi possível preparar a pasta de saves: {}", e);
    }
    let settings = Settings::load();
    // Só alterna quando a preferência é tela cheia: chamar set_fullscreen(false)
    // numa janela já em modo janela a redimensiona pelo tamanho externo.
    if settings.fullscreen {
        set_fullscreen(true);
    }

    // Abre o save mais recente (para "Carregar Jogo" já ter o que mostrar);
    // sem nenhum save, usa um banco em memória até o jogador escolher um slot.
    let (db, slot) = match latest_slot() {
        Some(slot) => (
            Db::open(&slot_path(slot).to_string_lossy())
                .unwrap_or_else(|e| panic!("não foi possível abrir o save do slot {}: {}", slot, e)),
            slot,
        ),
        None => (Db::open(":memory:").expect("banco em memória"), 1),
    };
    let tex = Textures::new();
    let mut game = Game::new(db, slot, settings);
    eprintln!(
        "janela: {:.0}x{:.0} pontos, dpi {}",
        screen_width(),
        screen_height(),
        screen_dpi_scale()
    );

    loop {
        let dt = get_frame_time().min(0.05);
        game.update(dt);

        clear_background(Color::from_rgba(0x1a, 0x1a, 0x2e, 255));

        game.draw_game(&tex);

        // Interface (em resolução da tela)
        set_default_camera();
        game.draw_ui(&tex);

        next_frame().await;
    }
}
