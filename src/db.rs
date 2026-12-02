//! Camada de persistência: um banco SQLite (`reino_pixel.db`).
//!
//! Tabelas:
//! - `player`          → personagem principal (posição, moedas e ficha de RPG)
//! - `npc`             → NPCs (nome, tile e estado da missão, quando têm uma)
//! - `collected_coin`  → moedas já coletadas, para não reaparecerem
//! - `item`            → catálogo de itens (tipo, espaço de equipamento, atributos)
//! - `player_item`     → inventário do personagem (item + quantidade)
//! - `equipment`       → item equipado em cada espaço (elmo, peitoral, armas...)
//! - `player_essence`  → essências de monstros coletadas
//!
//! O arquivo é criado e as tabelas preparadas automaticamente na primeira vez.
//! Bancos de versões anteriores recebem as colunas e tabelas novas sem perder
//! o progresso.

use crate::npc::QuestState;
use crate::player::{Dir, Stats};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row};

/// Espaços de equipamento, na ordem em que aparecem na tela.
pub const SLOTS: &[(&str, &str)] = &[
    ("helmet", "Elmo"),
    ("chest", "Peitoral"),
    ("gloves", "Luvas"),
    ("boots", "Botas"),
    ("pants", "Calça"),
    ("weapon_l", "Arma mão esquerda"),
    ("weapon_r", "Arma mão direita"),
    ("ring", "Anéis"),
];

/// Nome legível de um espaço de equipamento.
pub fn slot_label(slot: &str) -> &'static str {
    SLOTS
        .iter()
        .find(|(key, _)| *key == slot)
        .map(|(_, label)| *label)
        .unwrap_or("??")
}

/// Registro da tabela `player`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSave {
    pub name: String,
    pub race: String,
    pub x: f32,
    pub y: f32,
    pub dir: Dir,
    pub coins: i64,
    pub stats: Stats,
}

/// Registro da tabela `npc`.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcSave {
    pub key: String,
    pub name: String,
    pub tile_x: i64,
    pub tile_y: i64,
    /// `None` para NPCs sem missão.
    pub quest_state: Option<QuestState>,
}

/// Atributos que um item empresta a quem o equipa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ItemStats {
    pub item_level: i64,
    pub physical: i64,
    pub mental: i64,
    pub ability: i64,
}

impl ItemStats {
    /// Soma dos atributos de vários itens equipados.
    pub fn sum<'a>(items: impl IntoIterator<Item = &'a ItemStack>) -> Self {
        let mut total = ItemStats::default();
        for item in items {
            total.item_level += item.item_level;
            total.physical += item.physical;
            total.mental += item.mental;
            total.ability += item.ability;
        }
        total
    }

    /// Diferença entre dois itens (`None` conta como zero): `to - from`.
    pub fn between(from: Option<&ItemStack>, to: Option<&ItemStack>) -> Self {
        let f = from.map(ItemStack::stats).unwrap_or_default();
        let t = to.map(ItemStack::stats).unwrap_or_default();
        ItemStats {
            item_level: t.item_level - f.item_level,
            physical: t.physical - f.physical,
            mental: t.mental - f.mental,
            ability: t.ability - f.ability,
        }
    }
}

/// Um item do inventário (junção de `player_item` com `item`).
#[derive(Debug, Clone, PartialEq)]
pub struct ItemStack {
    pub key: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    /// Efeito ao usar, no formato `heal:10`. `None` = não usável.
    pub effect: Option<String>,
    pub quantity: i64,
    /// Espaço de equipamento (`helmet`, `weapon_r`...). `None` = não equipável.
    pub slot: Option<String>,
    pub item_level: i64,
    pub physical: i64,
    pub mental: i64,
    pub ability: i64,
}

impl ItemStack {
    pub fn stats(&self) -> ItemStats {
        ItemStats {
            item_level: self.item_level,
            physical: self.physical,
            mental: self.mental,
            ability: self.ability,
        }
    }

    /// Lê um item nas colunas key, name, description, kind, effect, quantity,
    /// slot, item_level, physical, mental, ability (nessa ordem).
    fn from_row(row: &Row) -> rusqlite::Result<ItemStack> {
        Ok(ItemStack {
            key: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            kind: row.get(3)?,
            effect: row.get(4)?,
            quantity: row.get(5)?,
            slot: row.get(6)?,
            item_level: row.get(7)?,
            physical: row.get(8)?,
            mental: row.get(9)?,
            ability: row.get(10)?,
        })
    }
}

/// Definição de um item do catálogo (o código é a fonte da verdade; o banco
/// guarda uma cópia para as consultas).
struct ItemDef {
    key: &'static str,
    name: &'static str,
    description: &'static str,
    kind: &'static str,
    effect: Option<&'static str>,
    price: i64,
    slot: Option<&'static str>,
    item_level: i64,
    physical: i64,
    mental: i64,
    ability: i64,
}

/// Item sem atributos e sem espaço de equipamento.
const NO_STATS: Option<&'static str> = None;

const ITEM_CATALOG: &[ItemDef] = &[
    ItemDef {
        key: "espada_madeira",
        name: "Espada de madeira",
        description: "Uma lâmina simples de madeira. Melhor que nada.",
        kind: "weapon",
        effect: None,
        price: 10,
        slot: Some("weapon_r"),
        item_level: 1,
        physical: 3,
        mental: 0,
        ability: 0,
    },
    ItemDef {
        key: "adaga",
        name: "Adaga",
        description: "Curta e rápida. Menos força, mais habilidade.",
        kind: "weapon",
        effect: None,
        price: 8,
        slot: Some("weapon_r"),
        item_level: 1,
        physical: 1,
        mental: 0,
        ability: 3,
    },
    ItemDef {
        key: "escudo_madeira",
        name: "Escudo de madeira",
        description: "Pesado, mas segura bem o braço esquerdo.",
        kind: "armor",
        effect: None,
        price: 12,
        slot: Some("weapon_l"),
        item_level: 1,
        physical: 1,
        mental: 2,
        ability: 0,
    },
    ItemDef {
        key: "chapeu_de_palha",
        name: "Chapéu de palha",
        description: "Protege do sol e dá um ar de aventureiro.",
        kind: "armor",
        effect: None,
        price: 6,
        slot: Some("helmet"),
        item_level: 1,
        physical: 0,
        mental: 1,
        ability: 1,
    },
    ItemDef {
        key: "tunica_de_tecido",
        name: "Túnica de tecido",
        description: "Leve e conforto para andar pelo vale.",
        kind: "armor",
        effect: None,
        price: 10,
        slot: Some("chest"),
        item_level: 1,
        physical: 1,
        mental: 2,
        ability: 0,
    },
    ItemDef {
        key: "luvas_de_couro",
        name: "Luvas de couro",
        description: "Ajudam a firmar a arma nos golpes.",
        kind: "armor",
        effect: None,
        price: 8,
        slot: Some("gloves"),
        item_level: 1,
        physical: 0,
        mental: 0,
        ability: 2,
    },
    ItemDef {
        key: "calca_de_tecido",
        name: "Calça de tecido",
        description: "Resistente o bastante para uma caminhada.",
        kind: "armor",
        effect: None,
        price: 8,
        slot: Some("pants"),
        item_level: 1,
        physical: 1,
        mental: 1,
        ability: 0,
    },
    ItemDef {
        key: "botas_de_couro",
        name: "Botas de couro",
        description: "Pés firmes em qualquer trilha.",
        kind: "armor",
        effect: None,
        price: 8,
        slot: Some("boots"),
        item_level: 1,
        physical: 1,
        mental: 0,
        ability: 1,
    },
    ItemDef {
        key: "anel_de_cobre",
        name: "Anel de cobre",
        description: "Um anel simples que parece clarear as ideias.",
        kind: "armor",
        effect: None,
        price: 15,
        slot: Some("ring"),
        item_level: 1,
        physical: 0,
        mental: 2,
        ability: 0,
    },
    ItemDef {
        key: "pocao_vida",
        name: "Poção de vida",
        description: "Líquido vermelho e adocicado. Recupera 10 de vida.",
        kind: "consumable",
        effect: Some("heal:10"),
        price: 15,
        slot: NO_STATS,
        item_level: 1,
        physical: 0,
        mental: 0,
        ability: 0,
    },
    ItemDef {
        key: "maca",
        name: "Maçã",
        description: "Vermelha e crocante. Recupera 4 de vida.",
        kind: "consumable",
        effect: Some("heal:4"),
        price: 3,
        slot: NO_STATS,
        item_level: 1,
        physical: 0,
        mental: 0,
        ability: 0,
    },
    ItemDef {
        key: "amuleto_do_vale",
        name: "Amuleto do Vale",
        description: "Presente do Vô Bento. Símbolo da gratidão do vale.",
        kind: "quest",
        effect: None,
        price: 0,
        slot: NO_STATS,
        item_level: 1,
        physical: 0,
        mental: 0,
        ability: 0,
    },
];

/// Equipamento básico entregue ao criar o personagem.
pub const EQUIPMENT_KIT: &[(&str, i64)] = &[
    ("espada_madeira", 1),
    ("adaga", 1),
    ("escudo_madeira", 1),
    ("tunica_de_tecido", 1),
    ("calca_de_tecido", 1),
    ("botas_de_couro", 1),
];

/// Itens que o personagem recebe ao ser criado.
pub const STARTER_KIT: &[(&str, i64)] = &[
    ("pocao_vida", 2),
    ("maca", 2),
    ("espada_madeira", 1),
    ("adaga", 1),
    ("escudo_madeira", 1),
    ("tunica_de_tecido", 1),
    ("calca_de_tecido", 1),
    ("botas_de_couro", 1),
];

/// Recompensa por concluir a missão do Vô Bento.
pub const QUEST_REWARD: &str = "amuleto_do_vale";

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS player (
    id            INTEGER PRIMARY KEY CHECK (id = 1),   -- existe um só personagem principal
    name          TEXT    NOT NULL DEFAULT 'Herói',
    pos_x         REAL    NOT NULL,
    pos_y         REAL    NOT NULL,
    direction     TEXT    NOT NULL DEFAULT 'down'
                          CHECK (direction IN ('down', 'up', 'left', 'right')),
    coins         INTEGER NOT NULL DEFAULT 0 CHECK (coins >= 0),
    -- ficha de RPG
    level         INTEGER NOT NULL DEFAULT 1 CHECK (level >= 1),
    xp            INTEGER NOT NULL DEFAULT 0 CHECK (xp >= 0),
    hp            INTEGER NOT NULL DEFAULT 20 CHECK (hp >= 0),
    max_hp        INTEGER NOT NULL DEFAULT 20 CHECK (max_hp > 0),
    attack        INTEGER NOT NULL DEFAULT 5,
    defense       INTEGER NOT NULL DEFAULT 3,
    playtime_sec  REAL    NOT NULL DEFAULT 0 CHECK (playtime_sec >= 0),
    -- raça escolhida no início do jogo (decisão permanente)
    race          TEXT    NOT NULL DEFAULT 'humano',
    created_at    TEXT    NOT NULL DEFAULT (datetime('now','localtime')),
    updated_at    TEXT    NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS npc (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    key         TEXT    NOT NULL UNIQUE,             -- identificador estável usado no código
    name        TEXT    NOT NULL,
    tile_x      INTEGER NOT NULL,
    tile_y      INTEGER NOT NULL,
    quest_state TEXT    CHECK (quest_state IN ('not_started', 'in_progress', 'completed')),
                        -- NULL = NPC sem missão
    created_at  TEXT    NOT NULL DEFAULT (datetime('now','localtime')),
    updated_at  TEXT    NOT NULL DEFAULT (datetime('now','localtime'))
);

CREATE TABLE IF NOT EXISTS collected_coin (
    tile_x       INTEGER NOT NULL,
    tile_y       INTEGER NOT NULL,
    collected_at TEXT    NOT NULL DEFAULT (datetime('now','localtime')),
    PRIMARY KEY (tile_x, tile_y)
);

CREATE TABLE IF NOT EXISTS item (
    key         TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('consumable', 'weapon', 'armor', 'quest')),
    effect      TEXT,                                   -- ex.: 'heal:10'; NULL = sem efeito
    price       INTEGER NOT NULL DEFAULT 0 CHECK (price >= 0),
    -- equipamento
    slot        TEXT    CHECK (slot IN ('helmet', 'chest', 'gloves', 'boots', 'pants',
                                        'weapon_l', 'weapon_r', 'ring')),
    item_level  INTEGER NOT NULL DEFAULT 1 CHECK (item_level >= 1),
    physical    INTEGER NOT NULL DEFAULT 0,
    mental      INTEGER NOT NULL DEFAULT 0,
    ability     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS player_item (
    player_id INTEGER NOT NULL REFERENCES player(id) ON DELETE CASCADE,
    item_key  TEXT    NOT NULL REFERENCES item(key) ON DELETE CASCADE,
    quantity  INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    PRIMARY KEY (player_id, item_key)
);

CREATE TABLE IF NOT EXISTS equipment (
    player_id INTEGER NOT NULL REFERENCES player(id) ON DELETE CASCADE,
    slot      TEXT    NOT NULL CHECK (slot IN ('helmet', 'chest', 'gloves', 'boots', 'pants',
                                               'weapon_l', 'weapon_r', 'ring')),
    item_key  TEXT    NOT NULL REFERENCES item(key) ON DELETE CASCADE,
    PRIMARY KEY (player_id, slot)
);

CREATE TABLE IF NOT EXISTS player_essence (
    player_id   INTEGER NOT NULL REFERENCES player(id) ON DELETE CASCADE,
    essence_key TEXT    NOT NULL,
    count       INTEGER NOT NULL DEFAULT 1 CHECK (count > 0),
    PRIMARY KEY (player_id, essence_key)
);

CREATE TABLE IF NOT EXISTS player_essence_equipped (
    player_id   INTEGER NOT NULL REFERENCES player(id) ON DELETE CASCADE,
    essence_key TEXT    NOT NULL,
    equipped_at TEXT    NOT NULL DEFAULT (datetime('now','localtime')),
    PRIMARY KEY (player_id, essence_key)
);
"#;

/// Colunas da ficha de RPG, adicionadas a bancos criados antes delas existirem.
const PLAYER_RPG_COLUMNS: &[(&str, &str)] = &[
    ("level", "INTEGER NOT NULL DEFAULT 1"),
    ("xp", "INTEGER NOT NULL DEFAULT 0"),
    ("hp", "INTEGER NOT NULL DEFAULT 20"),
    ("max_hp", "INTEGER NOT NULL DEFAULT 20"),
    ("attack", "INTEGER NOT NULL DEFAULT 5"),
    ("defense", "INTEGER NOT NULL DEFAULT 3"),
    ("playtime_sec", "REAL NOT NULL DEFAULT 0"),
    ("race", "TEXT NOT NULL DEFAULT 'humano'"),
];

/// Colunas de equipamento dos itens, adicionadas a bancos mais antigos.
const ITEM_EQUIPMENT_COLUMNS: &[(&str, &str)] = &[
    (
        "slot",
        "TEXT CHECK (slot IN ('helmet', 'chest', 'gloves', 'boots', 'pants', 'weapon_l', 'weapon_r', 'ring'))",
    ),
    ("item_level", "INTEGER NOT NULL DEFAULT 1"),
    ("physical", "INTEGER NOT NULL DEFAULT 0"),
    ("mental", "INTEGER NOT NULL DEFAULT 0"),
    ("ability", "INTEGER NOT NULL DEFAULT 0"),
];

pub struct Db {
    conn: Connection,
    /// Caminho do arquivo (para copiar o save em outro slot).
    path: String,
}

/// Resumo de um slot de salvamento, para a tela de escolha.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotInfo {
    pub name: String,
    pub level: i64,
    pub coins: i64,
    pub playtime: f32,
    /// Data e hora do último salvamento, como texto "AAAA-MM-DD HH:MM:SS".
    pub saved_at: String,
}

/// Lê o resumo de um slot sem manter o arquivo aberto. `None` se o arquivo
/// não existe, está vazio ou não é um banco do jogo.
pub fn slot_info(path: &str) -> Option<SlotInfo> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let has_player: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'player'",
            [],
            |r| r.get(0),
        )
        .ok()?;
    if has_player == 0 {
        return None;
    }
    conn.query_row(
        "SELECT name, level, coins, playtime_sec, updated_at FROM player WHERE id = 1",
        [],
        |row| {
            Ok(SlotInfo {
                name: row.get(0)?,
                level: row.get(1)?,
                coins: row.get(2)?,
                playtime: row.get(3)?,
                saved_at: row.get(4)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

impl Db {
    /// Abre (ou cria) o banco e garante que as tabelas existam.
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn, path)
    }

    fn init(conn: Connection, path: &str) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "foreign_keys", 1)?;
        conn.execute_batch(SCHEMA)?;
        let db = Db {
            conn,
            path: path.to_string(),
        };
        let old_player = db.upgrade_legacy_player()?;
        let old_items = db.upgrade_legacy_items()?;
        db.seed_items()?;
        if old_player {
            // Banco de antes do RPG: o personagem existente ganha o kit inicial
            for (key, quantity) in STARTER_KIT {
                db.give_item(key, *quantity)?;
            }
        }
        if old_items {
            // Banco de antes do equipamento: ganha as peças básicas que faltavam
            for (key, quantity) in EQUIPMENT_KIT {
                db.give_item(key, *quantity)?;
            }
        }
        Ok(db)
    }

    /// Adiciona colunas criadas depois da primeira versão. Devolve `true` se o
    /// banco era de antes da ficha de RPG existir.
    fn upgrade_legacy_player(&self) -> rusqlite::Result<bool> {
        let existing = self.columns("player")?;
        let legacy = !existing.iter().any(|c| c == "level");
        self.add_missing_columns("player", PLAYER_RPG_COLUMNS, &existing)?;
        Ok(legacy)
    }

    /// Adiciona as colunas de equipamento aos itens. Devolve `true` se o banco
    /// era de antes do equipamento existir.
    fn upgrade_legacy_items(&self) -> rusqlite::Result<bool> {
        let existing = self.columns("item")?;
        let legacy = !existing.iter().any(|c| c == "slot");
        self.add_missing_columns("item", ITEM_EQUIPMENT_COLUMNS, &existing)?;
        Ok(legacy)
    }

    fn add_missing_columns(
        &self,
        table: &str,
        columns: &[(&str, &str)],
        existing: &[String],
    ) -> rusqlite::Result<()> {
        for (name, decl) in columns {
            if !existing.iter().any(|c| c == name) {
                let sql = format!("ALTER TABLE {} ADD COLUMN {} {}", table, name, decl);
                self.conn.execute(&sql, [])?;
            }
        }
        Ok(())
    }

    fn columns(&self, table: &str) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.conn.prepare(&format!("PRAGMA table_info({})", table))?;
        let names = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(names)
    }

    /// Espelha o catálogo do código no banco (itens novos entram, existentes
    /// são atualizados; itens criados só no banco não são tocados).
    fn seed_items(&self) -> rusqlite::Result<()> {
        for item in ITEM_CATALOG {
            self.conn.execute(
                "INSERT INTO item (key, name, description, kind, effect, price,
                                   slot, item_level, physical, mental, ability)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(key) DO UPDATE SET
                     name        = excluded.name,
                     description = excluded.description,
                     kind        = excluded.kind,
                     effect      = excluded.effect,
                     price       = excluded.price,
                     slot        = excluded.slot,
                     item_level  = excluded.item_level,
                     physical    = excluded.physical,
                     mental      = excluded.mental,
                     ability     = excluded.ability",
                params![
                    item.key,
                    item.name,
                    item.description,
                    item.kind,
                    item.effect,
                    item.price,
                    item.slot,
                    item.item_level,
                    item.physical,
                    item.mental,
                    item.ability
                ],
            )?;
        }
        Ok(())
    }

    /// Copia o banco inteiro para `path` (usado para salvar em outro slot).
    pub fn backup_to(&self, path: &str) -> std::io::Result<()> {
        std::fs::copy(&self.path, path)?;
        Ok(())
    }

    /// Apaga todo o progresso (personagem, NPCs, moedas, itens, equipamento e
    /// essências), mantendo o catálogo de itens. Usado para um jogo novo.
    pub fn reset(&self) -> rusqlite::Result<()> {
        self.conn.execute_batch(
            "BEGIN;
             DELETE FROM player_essence_equipped;
             DELETE FROM player_essence;
             DELETE FROM equipment;
             DELETE FROM player_item;
             DELETE FROM collected_coin;
             DELETE FROM npc;
             DELETE FROM player;
             COMMIT;",
        )
    }

    // ------------------------------------------------------------------
    // Personagem principal
    // ------------------------------------------------------------------

    pub fn load_player(&self) -> rusqlite::Result<Option<PlayerSave>> {
        self.conn
            .query_row(
                "SELECT name, pos_x, pos_y, direction, coins,
                        level, xp, hp, max_hp, attack, defense, playtime_sec, race
                   FROM player WHERE id = 1",
                [],
                |row| {
                    let dir: String = row.get(3)?;
                    Ok(PlayerSave {
                        name: row.get(0)?,
                        race: row.get(12)?,
                        x: row.get(1)?,
                        y: row.get(2)?,
                        dir: Dir::parse(&dir).unwrap_or(Dir::Down),
                        coins: row.get(4)?,
                        stats: Stats {
                            level: row.get(5)?,
                            xp: row.get(6)?,
                            hp: row.get(7)?,
                            max_hp: row.get(8)?,
                            attack: row.get(9)?,
                            defense: row.get(10)?,
                            playtime: row.get(11)?,
                        },
                    })
                },
            )
            .optional()
    }

    /// Insere ou atualiza o personagem (sempre o registro de id 1).
    pub fn save_player(&self, player: &PlayerSave) -> rusqlite::Result<()> {
        let s = &player.stats;
        self.conn
            .execute(
                "INSERT INTO player (id, name, pos_x, pos_y, direction, coins,
                                     level, xp, hp, max_hp, attack, defense, playtime_sec, race)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET
                     name         = excluded.name,
                     pos_x        = excluded.pos_x,
                     pos_y        = excluded.pos_y,
                     direction    = excluded.direction,
                     coins        = excluded.coins,
                     level        = excluded.level,
                     xp           = excluded.xp,
                     hp           = excluded.hp,
                     max_hp       = excluded.max_hp,
                     attack       = excluded.attack,
                     defense      = excluded.defense,
                     playtime_sec = excluded.playtime_sec,
                     race         = excluded.race,
                     updated_at   = datetime('now','localtime')",
                params![
                    player.name,
                    player.x,
                    player.y,
                    player.dir.as_str(),
                    player.coins,
                    s.level,
                    s.xp,
                    s.hp,
                    s.max_hp,
                    s.attack,
                    s.defense,
                    s.playtime,
                    player.race,
                ],
            )?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // NPCs e missões
    // ------------------------------------------------------------------

    pub fn load_npcs(&self) -> rusqlite::Result<Vec<NpcSave>> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, name, tile_x, tile_y, quest_state FROM npc ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            let quest_state: Option<String> = row.get(4)?;
            Ok(NpcSave {
                key: row.get(0)?,
                name: row.get(1)?,
                tile_x: row.get(2)?,
                tile_y: row.get(3)?,
                quest_state: quest_state.as_deref().and_then(QuestState::parse),
            })
        })?;
        rows.collect()
    }

    /// Insere ou atualiza um NPC pela chave (`key`).
    pub fn save_npc(&self, npc: &NpcSave) -> rusqlite::Result<()> {
        self.conn
            .execute(
                "INSERT INTO npc (key, name, tile_x, tile_y, quest_state)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(key) DO UPDATE SET
                     name        = excluded.name,
                     tile_x      = excluded.tile_x,
                     tile_y      = excluded.tile_y,
                     quest_state = excluded.quest_state,
                     updated_at  = datetime('now','localtime')",
                params![
                    npc.key,
                    npc.name,
                    npc.tile_x,
                    npc.tile_y,
                    npc.quest_state.map(QuestState::as_str)
                ],
            )?;
        Ok(())
    }

    /// Atualiza só o estado da missão de um NPC.
    pub fn set_quest_state(&self, key: &str, state: QuestState) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE npc SET quest_state = ?1, updated_at = datetime('now','localtime') WHERE key = ?2",
            params![state.as_str(), key],
        )?;
        Ok(())
    }

    /// (missões concluídas, missões existentes)
    pub fn quest_progress(&self) -> rusqlite::Result<(usize, usize)> {
        let done: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM npc WHERE quest_state = 'completed'",
            [],
            |r| r.get(0),
        )?;
        let total: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM npc WHERE quest_state IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        Ok((done.max(0) as usize, total.max(0) as usize))
    }

    // ------------------------------------------------------------------
    // Moedas
    // ------------------------------------------------------------------

    pub fn collected_coins(&self) -> rusqlite::Result<Vec<(i64, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT tile_x, tile_y FROM collected_coin ORDER BY tile_y, tile_x")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    }

    /// Registra a moeda coletada e salva o personagem na mesma transação.
    pub fn collect_coin(
        &mut self,
        tile_x: i64,
        tile_y: i64,
        player: &PlayerSave,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO collected_coin (tile_x, tile_y) VALUES (?1, ?2)",
            params![tile_x, tile_y],
        )?;
        tx.execute(
            "UPDATE player
                SET coins = ?1, pos_x = ?2, pos_y = ?3, direction = ?4,
                    updated_at = datetime('now','localtime')
              WHERE id = 1",
            params![player.coins, player.x, player.y, player.dir.as_str()],
        )?;
        tx.commit()
    }

    // ------------------------------------------------------------------
    // Inventário e equipamento
    // ------------------------------------------------------------------

    /// Adiciona `quantity` unidades de um item ao inventário.
    pub fn give_item(&self, key: &str, quantity: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO player_item (player_id, item_key, quantity) VALUES (1, ?1, ?2)
             ON CONFLICT(player_id, item_key) DO UPDATE SET quantity = quantity + excluded.quantity",
            params![key, quantity],
        )?;
        Ok(())
    }

    /// Remove uma unidade de um item (apaga a linha quando era a última).
    pub fn take_item(&mut self, key: &str) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        // Nunca deixa a quantidade passar por zero (CHECK quantity > 0):
        // a última unidade remove a linha; as demais só decrementam.
        tx.execute(
            "DELETE FROM player_item
              WHERE player_id = 1 AND item_key = ?1 AND quantity <= 1",
            params![key],
        )?;
        tx.execute(
            "UPDATE player_item SET quantity = quantity - 1
              WHERE player_id = 1 AND item_key = ?1 AND quantity > 1",
            params![key],
        )?;
        // Sem o item, ele também deixa de estar equipado
        tx.execute(
            "DELETE FROM equipment
              WHERE player_id = 1 AND item_key = ?1
                AND NOT EXISTS (SELECT 1 FROM player_item
                                 WHERE player_id = 1 AND item_key = ?1)",
            params![key],
        )?;
        tx.commit()
    }

    /// Inventário completo, ordenado por tipo e nome.
    pub fn load_inventory(&self) -> rusqlite::Result<Vec<ItemStack>> {
        let mut stmt = self.conn.prepare(
            "SELECT i.key, i.name, i.description, i.kind, i.effect, pi.quantity,
                    i.slot, i.item_level, i.physical, i.mental, i.ability
               FROM player_item pi
               JOIN item i ON i.key = pi.item_key
              WHERE pi.player_id = 1
              ORDER BY CASE i.kind
                         WHEN 'weapon' THEN 0
                         WHEN 'armor' THEN 1
                         WHEN 'consumable' THEN 2
                         ELSE 3
                       END,
                       i.name",
        )?;
        let rows = stmt.query_map([], ItemStack::from_row)?;
        rows.collect()
    }

    /// Itens equipados: (espaço, item), na ordem dos espaços.
    pub fn load_equipment(&self) -> rusqlite::Result<Vec<(String, ItemStack)>> {
        let mut stmt = self.conn.prepare(
            "SELECT i.key, i.name, i.description, i.kind, i.effect, 1,
                    i.slot, i.item_level, i.physical, i.mental, i.ability, e.slot
               FROM equipment e
               JOIN item i ON i.key = e.item_key
              WHERE e.player_id = 1",
        )?;
        let rows = stmt.query_map([], |row| {
            let item = ItemStack::from_row(row)?;
            let slot: String = row.get(11)?;
            Ok((slot, item))
        })?;
        let mut items: Vec<(String, ItemStack)> = rows.collect::<rusqlite::Result<_>>()?;
        items.sort_by(|a, b| {
            let rank = |slot: &str| {
                SLOTS
                    .iter()
                    .position(|(key, _)| *key == slot)
                    .unwrap_or(usize::MAX)
            };
            rank(&a.0).cmp(&rank(&b.0))
        });
        Ok(items)
    }

    /// Equipa o item `item_key` no espaço `slot` (substitui o que estava lá).
    pub fn equip(&self, slot: &str, item_key: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO equipment (player_id, slot, item_key) VALUES (1, ?1, ?2)
             ON CONFLICT(player_id, slot) DO UPDATE SET item_key = excluded.item_key",
            params![slot, item_key],
        )?;
        Ok(())
    }

    /// Esvazia um espaço de equipamento (o item continua no inventário).
    pub fn unequip(&self, slot: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM equipment WHERE player_id = 1 AND slot = ?1",
            params![slot],
        )?;
        Ok(())
    }

    pub fn item_name(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row("SELECT name FROM item WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
    }

    // ------------------------------------------------------------------
    // Essências de monstros
    // ------------------------------------------------------------------

    /// Registra uma essência coletada e devolve a quantidade total desse tipo.
    pub fn give_essence(&self, key: &str) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO player_essence (player_id, essence_key, count) VALUES (1, ?1, 1)
             ON CONFLICT(player_id, essence_key) DO UPDATE SET count = count + 1",
            params![key],
        )?;
        self.conn.query_row(
            "SELECT count FROM player_essence WHERE player_id = 1 AND essence_key = ?1",
            params![key],
            |r| r.get(0),
        )
    }

    /// Essências coletadas: (chave, quantidade), da mais numerosa para a menos.
    pub fn load_essences(&self) -> rusqlite::Result<Vec<(String, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT essence_key, count FROM player_essence
              WHERE player_id = 1
              ORDER BY count DESC, essence_key",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    }

    // ------------------------------------------------------------------
    // Essências equipadas (escolha permanente; só o Santo desfaz)
    // ------------------------------------------------------------------

    /// Equipa uma essência do acervo. Cada tipo pode estar equipado uma vez.
    pub fn equip_essence(&self, key: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO player_essence_equipped (player_id, essence_key)
             VALUES (1, ?1)",
            params![key],
        )?;
        Ok(())
    }

    /// Remove uma essência equipada (ritual do Santo).
    pub fn unequip_essence(&self, key: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM player_essence_equipped WHERE player_id = 1 AND essence_key = ?1",
            params![key],
        )?;
        Ok(())
    }

    /// Chaves das essências equipadas.
    pub fn load_equipped_essences(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT essence_key FROM player_essence_equipped
              WHERE player_id = 1 ORDER BY essence_key",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> PlayerSave {
        PlayerSave {
            name: "Herói".into(),
            race: "humano".into(),
            x: 0.0,
            y: 0.0,
            dir: Dir::Down,
            coins: 0,
            stats: Stats::new(),
        }
    }

    #[test]
    fn cria_tabelas_e_persiste_personagem() {
        let db = Db::open(":memory:").unwrap();
        assert_eq!(db.load_player().unwrap(), None);

        let mut p = player();
        p.x = 100.5;
        p.y = 200.25;
        p.dir = Dir::Up;
        p.coins = 3;
        p.race = "anao".into();
        p.stats.hp = 7;
        p.stats.playtime = 12.5;
        db.save_player(&p).unwrap();
        assert_eq!(db.load_player().unwrap(), Some(p.clone()));

        // Atualizar mantém um único registro (id = 1)
        let mut p2 = p.clone();
        p2.coins = 5;
        p2.dir = Dir::Left;
        p2.stats.xp = 40;
        db.save_player(&p2).unwrap();
        assert_eq!(db.load_player().unwrap(), Some(p2));
        assert_eq!(db.load_player().unwrap().unwrap().race, "anao");

        let n: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM player", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn estado_da_missao_do_npc() {
        let db = Db::open(":memory:").unwrap();
        assert!(db.load_npcs().unwrap().is_empty());
        assert_eq!(db.quest_progress().unwrap(), (0, 0));

        let mut bento = NpcSave {
            key: "vo_bento".into(),
            name: "Vô Bento".into(),
            tile_x: 18,
            tile_y: 13,
            quest_state: Some(QuestState::NotStarted),
        };
        db.save_npc(&bento).unwrap();
        assert_eq!(db.load_npcs().unwrap(), vec![bento.clone()]);
        assert_eq!(db.quest_progress().unwrap(), (0, 1));

        // NPC sem missão não entra na contagem
        db.save_npc(&NpcSave {
            key: "viajante".into(),
            name: "Viajante".into(),
            tile_x: 5,
            tile_y: 5,
            quest_state: None,
        })
        .unwrap();
        assert_eq!(db.quest_progress().unwrap(), (0, 1));

        db.set_quest_state("vo_bento", QuestState::InProgress)
            .unwrap();
        bento.quest_state = Some(QuestState::InProgress);
        assert_eq!(db.load_npcs().unwrap()[0], bento.clone());

        db.set_quest_state("vo_bento", QuestState::Completed)
            .unwrap();
        assert_eq!(
            db.load_npcs().unwrap()[0].quest_state,
            Some(QuestState::Completed)
        );
        assert_eq!(db.quest_progress().unwrap(), (1, 1));

        // Salvar de novo mantém um registro por chave
        db.save_npc(&NpcSave {
            quest_state: Some(QuestState::Completed),
            ..bento.clone()
        })
        .unwrap();
        assert_eq!(db.load_npcs().unwrap().len(), 2);
    }

    #[test]
    fn moedas_coletadas_nao_duplicam() {
        let mut db = Db::open(":memory:").unwrap();
        let p = player();
        db.save_player(&p).unwrap();

        db.collect_coin(15, 14, &PlayerSave { coins: 1, ..p.clone() })
            .unwrap();
        // Moeda repetida é ignorada
        db.collect_coin(15, 14, &PlayerSave { coins: 2, ..p.clone() })
            .unwrap();
        db.collect_coin(21, 14, &PlayerSave { coins: 2, ..p.clone() })
            .unwrap();

        let mut coins = db.collected_coins().unwrap();
        coins.sort();
        assert_eq!(coins, vec![(15, 14), (21, 14)]);
        assert_eq!(db.load_player().unwrap().unwrap().coins, 2);
    }

    #[test]
    fn kit_inicial_e_inventario() {
        let mut db = Db::open(":memory:").unwrap();
        db.save_player(&player()).unwrap();

        // Catálogo criado automaticamente, com espaço de equipamento
        let sword = db.load_inventory().unwrap();
        assert!(sword.is_empty());
        assert_eq!(
            db.item_name(QUEST_REWARD).unwrap().as_deref(),
            Some("Amuleto do Vale")
        );

        db.give_item("espada_madeira", 1).unwrap();
        db.give_item("pocao_vida", 2).unwrap();
        let inv = db.load_inventory().unwrap();
        assert_eq!(inv[0].key, "espada_madeira");
        assert_eq!(inv[0].slot.as_deref(), Some("weapon_r"));
        assert_eq!(inv[0].physical, 3);
        assert_eq!(inv[1].quantity, 2);

        // Usar uma poção: 2 -> 1
        db.take_item("pocao_vida").unwrap();
        assert_eq!(db.load_inventory().unwrap()[1].quantity, 1);
        // Receber outra: 1 -> 2
        db.give_item("pocao_vida", 1).unwrap();
        assert_eq!(db.load_inventory().unwrap()[1].quantity, 2);
        // Esgotar: 2 -> 1 -> removido
        db.take_item("pocao_vida").unwrap();
        db.take_item("pocao_vida").unwrap();
        let keys: Vec<String> = db.load_inventory().unwrap().into_iter().map(|i| i.key).collect();
        assert!(!keys.contains(&"pocao_vida".to_string()));

        // Recompensa da missão
        db.give_item(QUEST_REWARD, 1).unwrap();
        let amulet = db
            .load_inventory()
            .unwrap()
            .into_iter()
            .find(|i| i.key == QUEST_REWARD)
            .unwrap();
        assert_eq!(amulet.kind, "quest");
        assert_eq!(amulet.slot, None);
    }

    #[test]
    fn equipa_e_desequipa_itens() {
        let mut db = Db::open(":memory:").unwrap();
        db.save_player(&player()).unwrap();
        for (key, quantity) in EQUIPMENT_KIT {
            db.give_item(key, *quantity).unwrap();
        }
        assert!(db.load_equipment().unwrap().is_empty());

        db.equip("weapon_r", "espada_madeira").unwrap();
        db.equip("chest", "tunica_de_tecido").unwrap();
        let equipped = db.load_equipment().unwrap();
        assert_eq!(equipped.len(), 2);
        assert_eq!(equipped[0].0, "chest"); // na ordem dos espaços
        assert_eq!(equipped[1].0, "weapon_r");
        let stats = ItemStats::sum(equipped.iter().map(|(_, item)| item));
        assert_eq!(
            stats,
            ItemStats {
                item_level: 2,
                physical: 4,
                mental: 2,
                ability: 0
            }
        );

        // Trocar a espada pela adaga no mesmo espaço
        db.equip("weapon_r", "adaga").unwrap();
        let stats = ItemStats::sum(db.load_equipment().unwrap().iter().map(|(_, i)| i));
        assert_eq!(stats.physical, 2);
        assert_eq!(stats.ability, 3);

        // Desequipar: o item continua no inventário
        db.unequip("weapon_r").unwrap();
        assert_eq!(db.load_equipment().unwrap().len(), 1);
        let keys: Vec<String> = db
            .load_inventory()
            .unwrap()
            .into_iter()
            .map(|i| i.key)
            .collect();
        assert!(keys.contains(&"adaga".to_string()));

        // Esgotar um item equipado remove o equipamento junto
        db.equip("ring", "anel_de_cobre").unwrap();
        db.give_item("anel_de_cobre", 1).unwrap();
        db.take_item("anel_de_cobre").unwrap();
        db.take_item("anel_de_cobre").unwrap();
        assert!(!db
            .load_equipment()
            .unwrap()
            .iter()
            .any(|(slot, _)| slot == "ring"));
    }

    #[test]
    fn essencias_somam_por_tipo() {
        let db = Db::open(":memory:").unwrap();
        db.save_player(&player()).unwrap();
        assert!(db.load_essences().unwrap().is_empty());

        assert_eq!(db.give_essence("slime").unwrap(), 1);
        assert_eq!(db.give_essence("slime").unwrap(), 2);
        assert_eq!(db.give_essence("orc").unwrap(), 1);
        assert_eq!(
            db.load_essences().unwrap(),
            vec![("slime".to_string(), 2), ("orc".to_string(), 1)]
        );

        // Equipar é uma escolha persistente: uma vez por tipo, só sai pelo ritual
        assert!(db.load_equipped_essences().unwrap().is_empty());
        db.equip_essence("slime").unwrap();
        db.equip_essence("slime").unwrap(); // repetido não duplica
        db.equip_essence("orc").unwrap();
        assert_eq!(
            db.load_equipped_essences().unwrap(),
            vec!["orc".to_string(), "slime".to_string()]
        );
        db.unequip_essence("slime").unwrap();
        assert_eq!(db.load_equipped_essences().unwrap(), vec!["orc".to_string()]);
        // A coleção continua intacta
        assert_eq!(db.load_essences().unwrap().len(), 2);
    }

    #[test]
    fn banco_antigo_recebe_ficha_e_kit() {
        // Banco como era na primeira versão: player sem ficha de RPG
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE player (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                name TEXT NOT NULL DEFAULT 'Herói',
                pos_x REAL NOT NULL, pos_y REAL NOT NULL,
                direction TEXT NOT NULL DEFAULT 'down', coins INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
             );
             INSERT INTO player (id, pos_x, pos_y, coins) VALUES (1, 352, 256, 4);",
        )
        .unwrap();

        let db = Db::init(conn, ":memory:").unwrap();

        // Progresso antigo preservado e ficha com valores padrão
        let p = db.load_player().unwrap().unwrap();
        assert_eq!(p.coins, 4);
        assert_eq!(p.stats, Stats::new());

        // Colunas novas existem
        let cols = db.columns("player").unwrap();
        for (name, _) in PLAYER_RPG_COLUMNS {
            assert!(cols.iter().any(|c| c == name), "coluna {} ausente", name);
        }

        // Personagem antigo recebeu o kit inicial completo
        assert_eq!(db.load_inventory().unwrap().len(), STARTER_KIT.len());
    }

    #[test]
    fn banco_antigo_recebe_equipamento_dos_itens() {
        // Banco da versão da ficha de RPG: item sem colunas de equipamento
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE player (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                name TEXT NOT NULL DEFAULT 'Herói',
                pos_x REAL NOT NULL, pos_y REAL NOT NULL,
                direction TEXT NOT NULL DEFAULT 'down', coins INTEGER NOT NULL DEFAULT 0,
                level INTEGER NOT NULL DEFAULT 1, xp INTEGER NOT NULL DEFAULT 0,
                hp INTEGER NOT NULL DEFAULT 20, max_hp INTEGER NOT NULL DEFAULT 20,
                attack INTEGER NOT NULL DEFAULT 5, defense INTEGER NOT NULL DEFAULT 3,
                playtime_sec REAL NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
             );             CREATE TABLE item (
                key TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL,
                kind TEXT NOT NULL CHECK (kind IN ('consumable', 'weapon', 'armor', 'quest')),
                effect TEXT, price INTEGER NOT NULL DEFAULT 0 CHECK (price >= 0)
             );
             CREATE TABLE player_item (
                player_id INTEGER NOT NULL REFERENCES player(id) ON DELETE CASCADE,
                item_key TEXT NOT NULL REFERENCES item(key) ON DELETE CASCADE,
                quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
                PRIMARY KEY (player_id, item_key)
             );
             INSERT INTO player (id, pos_x, pos_y, coins) VALUES (1, 352, 256, 8);
             INSERT INTO item (key, name, description, kind) VALUES ('espada_madeira', 'Espada', '...', 'weapon');
             INSERT INTO player_item VALUES (1, 'espada_madeira', 1);",
        )
        .unwrap();

        let db = Db::init(conn, ":memory:").unwrap();

        let cols = db.columns("item").unwrap();
        for (name, _) in ITEM_EQUIPMENT_COLUMNS {
            assert!(cols.iter().any(|c| c == name), "coluna {} ausente", name);
        }
        // Item existente atualizado com o espaço e atributos do catálogo
        let sword = db
            .load_inventory()
            .unwrap()
            .into_iter()
            .find(|i| i.key == "espada_madeira")
            .unwrap();
        assert_eq!(sword.slot.as_deref(), Some("weapon_r"));
        assert_eq!(sword.physical, 3);
        // Peças básicas que faltavam foram entregues
        let keys: Vec<String> = db
            .load_inventory()
            .unwrap()
            .into_iter()
            .map(|i| i.key)
            .collect();
        for (key, _) in EQUIPMENT_KIT {
            assert!(keys.iter().any(|k| k == key), "kit sem {}", key);
        }
        assert!(db.load_equipment().unwrap().is_empty());
    }

    #[test]
    fn slots_resumo_copia_e_reset() {
        let dir = std::env::temp_dir().join(format!("reino-teste-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pa = dir.join("slot_a.db").to_string_lossy().to_string();
        let pb = dir.join("slot_b.db").to_string_lossy().to_string();

        // Slot ainda inexistente
        assert_eq!(slot_info(&pa), None);

        let db = Db::open(&pa).unwrap();
        let mut p = player();
        p.name = "Aventureiro".into();
        p.coins = 7;
        p.stats.level = 3;
        p.stats.playtime = 65.0;
        db.save_player(&p).unwrap();
        db.give_item("espada_madeira", 1).unwrap();

        let info = slot_info(&pa).unwrap();
        assert_eq!(info.name, "Aventureiro");
        assert_eq!(info.level, 3);
        assert_eq!(info.coins, 7);
        assert!(info.saved_at.contains('-'), "data não formatada: {}", info.saved_at);

        // Copiar para outro slot leva tudo
        db.backup_to(&pb).unwrap();
        let copy = Db::open(&pb).unwrap();
        assert_eq!(copy.load_player().unwrap().unwrap().name, "Aventureiro");
        assert_eq!(copy.load_inventory().unwrap().len(), 1);

        // Reset deixa só o catálogo
        copy.reset().unwrap();
        assert_eq!(copy.load_player().unwrap(), None);
        assert!(copy.load_inventory().unwrap().is_empty());
        assert!(copy.load_npcs().unwrap().is_empty());
        assert_eq!(
            copy.item_name("espada_madeira").unwrap().as_deref(),
            Some("Espada de madeira")
        );
        assert_eq!(slot_info(&pb), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
