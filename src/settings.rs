//! Configurações globais do jogo (valem para todos os saves), guardadas em um
//! arquivo de texto simples em `saves/settings.txt`.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { fullscreen: false }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        PathBuf::from(crate::SAVE_DIR).join("settings.txt")
    }

    /// Carrega as configurações; valores ausentes ou desconhecidos ficam com o
    /// padrão (chaves antigas no arquivo são simplesmente ignoradas).
    pub fn load() -> Self {
        let mut settings = Settings::default();
        let Ok(text) = std::fs::read_to_string(Self::path()) else {
            return settings;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if let Some(parsed) = Self::parse(key.trim(), value.trim(), settings) {
                settings = parsed;
            }
        }
        settings
    }

    /// Interpreta uma linha `chave=valor` sobre as configurações atuais.
    fn parse(key: &str, value: &str, current: Settings) -> Option<Settings> {
        let mut next = current;
        match (key, value) {
            ("fullscreen", "1") => next.fullscreen = true,
            ("fullscreen", "0") => next.fullscreen = false,
            _ => return None,
        }
        Some(next)
    }

    pub fn save(&self) {
        let text = format!("fullscreen={}\n", if self.fullscreen { 1 } else { 0 });
        if let Err(e) = std::fs::write(Self::path(), text) {
            eprintln!("erro ao salvar as configurações: {}", e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_valores_conhecidos_e_ignora_o_resto() {
        let mut settings = Settings::default();
        assert!(!settings.fullscreen);

        // Chave antiga, removida do jogo, é ignorada
        assert!(Settings::parse("hints", "0", settings).is_none());
        // Valor inválido também
        assert!(Settings::parse("fullscreen", "talvez", settings).is_none());

        settings = Settings::parse("fullscreen", "1", settings).unwrap();
        assert!(settings.fullscreen);
        settings = Settings::parse("fullscreen", "0", settings).unwrap();
        assert!(!settings.fullscreen);
    }
}
