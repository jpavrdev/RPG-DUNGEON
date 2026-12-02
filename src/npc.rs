//! NPCs com diálogo. O Vô Bento tem uma missão; o Santo Anselmo é o único
//! capaz de remover uma essência equipada, por um preço alto.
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

/// O que acontece quando o diálogo termina.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NpcAction {
    /// A missão mudou de estado (gravar no banco).
    Quest(QuestState),
    /// O Santo oferece o ritual: abrir a tela de remoção de essência.
    RemoveEssence,
}

pub const BENTO_KEY: &str = "vo_bento";
pub const SANTO_KEY: &str = "santo_anselmo";
/// Preço do ritual do Santo, por essência removida.
pub const SANTO_REMOVAL_PRICE: i64 = 200;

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

// Falas do Santo Anselmo.
const LINES_SANTO_EMPTY: &[&str] = &[
    "Paz, viajante.",
    "Nenhuma essência está ligada à sua alma. Nada há para eu desfazer hoje.",
];

const LINES_SANTO_OFFER: &[&str] = &[
    "Paz, viajante.",
    "Sinto essências presas à sua alma. Posso desprendê-las, mas o ritual custa caro.",
    "São 200 moedas por essência, e o bônus dela se perde para sempre.",
    "Se é isso que quer, mostre-me o que devo desfazer.",
];

fn own(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| l.to_string()).collect()
}

pub struct Npc {
    pub key: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// `None` para NPCs sem missão (como o Santo).
    pub quest_state: Option<QuestState>,
    /// Índice da fala atual quando há diálogo aberto.
    dialog: Option<usize>,
    lines: Vec<String>,
    /// Ação a executar quando este diálogo terminar.
    on_close: Option<NpcAction>,
}

impl Npc {
    pub fn new(key: String, name: String, tx: usize, ty: usize) -> Self {
        let quest = match key.as_str() {
            BENTO_KEY => Some(QuestState::NotStarted),
            _ => None,
        };
        Npc {
            key,
            name,
            x: tx as f32 * TILE,
            y: ty as f32 * TILE,
            quest_state: quest,
            dialog: None,
            lines: Vec::new(),
            on_close: None,
        }
    }

    pub fn from_save(save: NpcSave) -> Self {
        Npc {
            key: save.key,
            name: save.name,
            x: save.tile_x as f32 * TILE,
            y: save.tile_y as f32 * TILE,
            quest_state: save.quest_state,
            dialog: None,
            lines: Vec::new(),
            on_close: None,
        }
    }

    pub fn to_save(&self) -> NpcSave {
        NpcSave {
            key: self.key.clone(),
            name: self.name.clone(),
            tile_x: (self.x / TILE) as i64,
            tile_y: (self.y / TILE) as i64,
            quest_state: self.quest_state,
        }
    }

    /// Inicia a conversa. As falas dependem do NPC, do estado da missão e do
    /// progresso do jogador.
    pub fn open(&mut self, coins: usize, total: usize, has_equipped_essence: bool) {
        let (lines, action) = match self.key.as_str() {
            BENTO_KEY => self.bento_lines(coins, total),
            SANTO_KEY => {
                if has_equipped_essence {
                    (own(LINES_SANTO_OFFER), Some(NpcAction::RemoveEssence))
                } else {
                    (own(LINES_SANTO_EMPTY), None)
                }
            }
            _ => (vec!["...".to_string()], None),
        };
        self.lines = lines;
        self.on_close = action;
        self.dialog = Some(0);
    }

    fn bento_lines(&self, coins: usize, total: usize) -> (Vec<String>, Option<NpcAction>) {
        let complete = total > 0 && coins >= total;
        match (self.quest_state.unwrap_or(QuestState::NotStarted), complete) {
            // Já tinha tudo antes mesmo de aceitar: vai direto para a entrega
            (QuestState::NotStarted, true) => (
                own(LINES_COMPLETE),
                Some(NpcAction::Quest(QuestState::Completed)),
            ),
            (QuestState::NotStarted, false) => (
                own(LINES_INTRO),
                Some(NpcAction::Quest(QuestState::InProgress)),
            ),
            (QuestState::InProgress, true) => (
                own(LINES_COMPLETE),
                Some(NpcAction::Quest(QuestState::Completed)),
            ),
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
        }
    }

    /// Avança para a próxima fala; fecha no fim. Devolve a ação combinada
    /// para o fechamento, se houver (e ainda não tiver sido devolvida).
    pub fn advance(&mut self) -> Option<NpcAction> {
        match self.dialog {
            Some(i) if i + 1 < self.lines.len() => {
                self.dialog = Some(i + 1);
                None
            }
            _ => {
                self.dialog = None;
                let action = self.on_close.take();
                if let Some(NpcAction::Quest(state)) = action {
                    self.quest_state = Some(state);
                }
                action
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
    pub fn has_news(&self, all_coins: bool, has_equipped_essence: bool) -> bool {
        match self.key.as_str() {
            BENTO_KEY => match self.quest_state.unwrap_or(QuestState::NotStarted) {
                QuestState::NotStarted => true,
                QuestState::InProgress => all_coins,
                QuestState::Completed => false,
            },
            SANTO_KEY => has_equipped_essence,
            _ => false,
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
        let sprite = if self.key == SANTO_KEY {
            &tex.santo
        } else {
            &tex.npc
        };
        draw_texture(sprite, self.x, self.y, WHITE);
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

    /// Avança o diálogo até fechar e devolve a ação do fechamento (se houve).
    fn fechar_dialogo(npc: &mut Npc) -> Option<NpcAction> {
        let mut action = None;
        while npc.is_talking() {
            action = npc.advance().or(action);
        }
        action
    }

    #[test]
    fn missao_avanca_not_started_in_progress_completed() {
        let mut npc = Npc::new(BENTO_KEY.into(), "Vô Bento".into(), 18, 13);
        assert_eq!(npc.quest_state, Some(QuestState::NotStarted));
        assert!(npc.has_news(false, false));

        // Primeira conversa: aceita a missão
        npc.open(0, 8, false);
        assert_eq!(npc.current_line(), Some(LINES_INTRO[0]));
        assert_eq!(
            fechar_dialogo(&mut npc),
            Some(NpcAction::Quest(QuestState::InProgress))
        );
        assert_eq!(npc.quest_state, Some(QuestState::InProgress));
        assert!(!npc.has_news(false, false));

        // No meio da missão: só lembrete, o estado não muda
        npc.open(3, 8, false);
        assert_eq!(npc.current_line(), Some(LINES_REMINDER[0]));
        assert_eq!(npc.advance(), None);
        assert!(npc.current_line().unwrap().contains("3 de 8"));
        assert_eq!(fechar_dialogo(&mut npc), None);
        assert_eq!(npc.quest_state, Some(QuestState::InProgress));

        // Com tudo coletado: entrega e conclui
        npc.open(8, 8, false);
        assert_eq!(npc.current_line(), Some(LINES_COMPLETE[0]));
        assert_eq!(
            fechar_dialogo(&mut npc),
            Some(NpcAction::Quest(QuestState::Completed))
        );
        assert_eq!(npc.quest_state, Some(QuestState::Completed));
        assert!(!npc.has_news(true, false));

        // Depois de concluída: só agradecimento
        npc.open(8, 8, false);
        assert_eq!(npc.current_line(), Some(LINES_THANKS[0]));
        assert_eq!(fechar_dialogo(&mut npc), None);
        assert_eq!(npc.quest_state, Some(QuestState::Completed));
    }

    #[test]
    fn santo_so_oferece_o_ritual_com_essencia_equipada() {
        let mut santo = Npc::new(SANTO_KEY.into(), "Santo Anselmo".into(), 30, 9);
        assert_eq!(santo.quest_state, None);

        // Sem essência equipada: nada a fazer, nem "!" sobre a cabeça
        assert!(!santo.has_news(false, false));
        santo.open(0, 8, false);
        assert_eq!(santo.current_line(), Some(LINES_SANTO_EMPTY[0]));
        assert_eq!(fechar_dialogo(&mut santo), None);

        // Com essência equipada: oferece o ritual
        assert!(santo.has_news(false, true));
        santo.open(0, 8, true);
        assert_eq!(santo.current_line(), Some(LINES_SANTO_OFFER[0]));
        assert_eq!(fechar_dialogo(&mut santo), Some(NpcAction::RemoveEssence));
    }

    #[test]
    fn salvar_e_carregar_mantem_o_estado() {
        let mut npc = Npc::new(BENTO_KEY.into(), "Vô Bento".into(), 18, 13);
        npc.quest_state = Some(QuestState::InProgress);
        let carregado = Npc::from_save(npc.to_save());
        assert_eq!(carregado.key, BENTO_KEY);
        assert_eq!(carregado.name, "Vô Bento");
        assert_eq!((carregado.x, carregado.y), (npc.x, npc.y));
        assert_eq!(carregado.quest_state, Some(QuestState::InProgress));

        let santo = Npc::from_save(
            Npc::new(SANTO_KEY.into(), "Santo Anselmo".into(), 30, 9).to_save(),
        );
        assert_eq!(santo.quest_state, None);
    }
}
