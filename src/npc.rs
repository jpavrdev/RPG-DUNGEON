//! NPC com diálogo e missão.
//!
//! O estado da missão (`not_started` → `in_progress` → `completed`) fica salvo
//! no banco e decide quais falas o NPC usa.

use crate::db::NpcSave;
use crate::map::TILE;
use crate::player::Player;
use crate::sprites::Textures;
use macroquad::prelude::*;

/// Estado da missão de um NPC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuestState {
    /// Ainda não aceitou a missão (primeira conversa).
    NotStarted,
    /// Missão aceita, ainda não concluída.
    InProgress,
    /// Missão concluída.
    Completed,
}

impl QuestState {
    pub fn as_str(self) -> &'static str {
        match self {
            QuestState::NotStarted => "not_started",
            QuestState::InProgress => "in_progress",
            QuestState::Completed => "completed",
        }
    }

    pub fn parse(s: &str) -> Option<QuestState> {
        match s {
            "not_started" => Some(QuestState::NotStarted),
            "in_progress" => Some(QuestState::InProgress),
            "completed" => Some(QuestState::Completed),
            _ => None,
        }
    }
}

// Falas do Vô Bento. `{n}` e `{total}` são substituídos pela contagem de moedas.
const LINES_INTRO: &[&str] = &[
    "Olá, jovem! Bem-vindo ao Vale Pixel.",
    "Eu era o guardião das 8 moedas douradas do vale...",
    "...mas o vento espalhou todas elas pela trilha e pelo jardim.",
    "Será que você as encontra para mim? Fique de olho nos arbustos!",
    "Combinado: volte aqui quando tiver todas nas mãos!",
];

const LINES_REMINDER: &[&str] = &[
    "Como vai a busca, jovem?",
    "Você já encontrou {n} de {total} moedas. Não desista!",
    "Elas brilham pela trilha, perto do lago e ao redor da casa.",
];

const LINES_COMPLETE: &[&str] = &[
    "Minhas moedas! Você encontrou todas as 8!",
    "Você tem um coração de ouro, jovem. O vale agradeço!",
    "Volte sempre que quiser. A porta da minha casa é sua!",
];

const LINES_THANKS: &[&str] = &[
    "Que bom ver você por aqui, jovem!",
    "O vale está em paz graças a você. Descanse um pouco!",
];

fn own(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| l.to_string()).collect()
}

pub struct Npc {
    pub key: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub quest_state: QuestState,
    /// Índice da fala atual quando há diálogo aberto.
    dialog: Option<usize>,
    lines: Vec<String>,
    /// Estado em que a missão entra quando este diálogo termina.
    closes_to: Option<QuestState>,
}

impl Npc {
    pub fn new(key: String, name: String, tx: usize, ty: usize) -> Self {
        Npc {
            key,
            name,
            x: tx as f32 * TILE,
            y: ty as f32 * TILE,
            quest_state: QuestState::NotStarted,
            dialog: None,
            lines: Vec::new(),
            closes_to: None,
        }
    }

    pub fn from_save(save: NpcSave) -> Self {
        Npc {
            key: save.key,
            name: save.name,
            x: save.tile_x as f32 * TILE,
            y: save.tile_y as f32 * TILE,
            quest_state: save.quest_state.unwrap_or(QuestState::NotStarted),
            dialog: None,
            lines: Vec::new(),
            closes_to: None,
        }
    }

    pub fn to_save(&self) -> NpcSave {
        NpcSave {
            key: self.key.clone(),
            name: self.name.clone(),
            tile_x: (self.x / TILE) as i64,
            tile_y: (self.y / TILE) as i64,
            quest_state: Some(self.quest_state),
        }
    }

    /// Inicia a conversa. As falas dependem do estado da missão e do progresso.
    pub fn open(&mut self, coins: usize, total: usize) {
        let complete = total > 0 && coins >= total;
        let (lines, next) = match (self.quest_state, complete) {
            // Já tinha tudo antes mesmo de aceitar: vai direto para a entrega
            (QuestState::NotStarted, true) => (own(LINES_COMPLETE), Some(QuestState::Completed)),
            (QuestState::NotStarted, false) => (own(LINES_INTRO), Some(QuestState::InProgress)),
            (QuestState::InProgress, true) => (own(LINES_COMPLETE), Some(QuestState::Completed)),
            (QuestState::InProgress, false) => (
                LINES_REMINDER
                    .iter()
                    .map(|l| {
                        l.replace("{n}", &coins.to_string())
                            .replace("{total}", &total.to_string())
                    })
                    .collect(),
                None,
            ),
            (QuestState::Completed, _) => (own(LINES_THANKS), None),
        };
        self.lines = lines;
        self.closes_to = next;
        self.dialog = Some(0);
    }

    /// Avança para a próxima fala; fecha no fim.
    /// Devolve o novo estado da missão se ele tiver mudado ao fechar.
    pub fn advance(&mut self) -> Option<QuestState> {
        match self.dialog {
            Some(i) if i + 1 < self.lines.len() => {
                self.dialog = Some(i + 1);
                None
            }
            _ => {
                self.dialog = None;
                self.closes_to.take().map(|state| {
                    self.quest_state = state;
                    state
                })
            }
        }
    }

    pub fn current_line(&self) -> Option<&str> {
        self.dialog.map(|i| self.lines[i].as_str())
    }

    /// Há um diálogo aberto com este NPC?
    pub fn is_talking(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn is_last_line(&self) -> bool {
        self.dialog == Some(self.lines.len().saturating_sub(1))
    }

    /// Tem algo novo a dizer (mostra o "!" quando o jogador chega perto).
    pub fn has_news(&self, all_coins: bool) -> bool {
        match self.quest_state {
            QuestState::NotStarted => true,
            QuestState::InProgress => all_coins,
            QuestState::Completed => false,
        }
    }

    pub fn near(&self, player: &Player) -> bool {
        let dx = player.x - self.x;
        let dy = player.y - self.y;
        dx * dx + dy * dy < 40.0 * 40.0
    }

    /// Corpo do NPC: retângulo sólido que impede o jogador de atravessá-lo.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x + 1.0, self.y + 2.0, 14.0, 18.0)
    }

    pub fn draw(&self, tex: &Textures) {
        draw_texture(&tex.npc, self.x, self.y, WHITE);
    }

    /// Balão de "!" mostrado quando o jogador está por perto.
    pub fn draw_indicator(&self) {
        let cx = self.x + 8.0;
        let top = self.y - 16.0;

        // caixinha branca com contorno
        draw_rectangle(cx - 6.0, top - 1.0, 12.0, 14.0, Color::from_rgba(0x2b, 0x2b, 0x3b, 255));
        draw_rectangle(cx - 5.0, top, 10.0, 12.0, WHITE);
        draw_rectangle(cx - 3.0, top + 12.0, 6.0, 2.0, WHITE);
        draw_rectangle(cx - 4.0, top + 12.0, 1.0, 1.0, Color::from_rgba(0x2b, 0x2b, 0x3b, 255));
        draw_rectangle(cx + 3.0, top + 12.0, 1.0, 1.0, Color::from_rgba(0x2b, 0x2b, 0x3b, 255));

        // exclamação
        draw_rectangle(cx - 1.0, top + 2.0, 2.0, 5.0, Color::from_rgba(0x2b, 0x2b, 0x3b, 255));
        draw_rectangle(cx - 1.0, top + 9.0, 2.0, 2.0, Color::from_rgba(0x2b, 0x2b, 0x3b, 255));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Avança o diálogo até fechar e devolve a mudança de estado (se houve).
    fn fechar_dialogo(npc: &mut Npc) -> Option<QuestState> {
        let mut mudou = None;
        while npc.dialog.is_some() {
            mudou = npc.advance().or(mudou);
        }
        mudou
    }

    #[test]
    fn missao_avanca_not_started_in_progress_completed() {
        let mut npc = Npc::new("vo_bento".into(), "Vô Bento".into(), 18, 13);
        assert_eq!(npc.quest_state, QuestState::NotStarted);
        assert!(npc.has_news(false));

        // Primeira conversa: aceita a missão
        npc.open(0, 8);
        assert_eq!(npc.current_line(), Some(LINES_INTRO[0]));
        assert_eq!(fechar_dialogo(&mut npc), Some(QuestState::InProgress));
        assert_eq!(npc.quest_state, QuestState::InProgress);
        assert!(!npc.has_news(false));

        // No meio da missão: só lembrete, o estado não muda
        npc.open(3, 8);
        assert_eq!(npc.current_line(), Some(LINES_REMINDER[0]));
        assert_eq!(npc.advance(), None);
        assert!(npc.current_line().unwrap().contains("3 de 8"));
        assert_eq!(fechar_dialogo(&mut npc), None);
        assert_eq!(npc.quest_state, QuestState::InProgress);

        // Com tudo coletado: entrega e conclui
        npc.open(8, 8);
        assert_eq!(npc.current_line(), Some(LINES_COMPLETE[0]));
        assert_eq!(fechar_dialogo(&mut npc), Some(QuestState::Completed));
        assert_eq!(npc.quest_state, QuestState::Completed);
        assert!(!npc.has_news(true));

        // Depois de concluída: só agradecimento
        npc.open(8, 8);
        assert_eq!(npc.current_line(), Some(LINES_THANKS[0]));
        assert_eq!(fechar_dialogo(&mut npc), None);
        assert_eq!(npc.quest_state, QuestState::Completed);
    }

    #[test]
    fn salvar_e_carregar_mantem_o_estado() {
        let mut npc = Npc::new("vo_bento".into(), "Vô Bento".into(), 18, 13);
        npc.quest_state = QuestState::InProgress;

        let carregado = Npc::from_save(npc.to_save());
        assert_eq!(carregado.key, "vo_bento");
        assert_eq!(carregado.name, "Vô Bento");
        assert_eq!((carregado.x, carregado.y), (npc.x, npc.y));
        assert_eq!(carregado.quest_state, QuestState::InProgress);
    }
}
