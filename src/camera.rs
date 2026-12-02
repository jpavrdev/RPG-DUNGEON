//! Câmera 2D que segue o jogador com suavização e respeita os limites do mapa.

use crate::SCALE;
use macroquad::prelude::*;

pub struct Camera {
    pub x: f32,
    pub y: f32,
}

impl Camera {
    pub fn new() -> Self {
        Camera { x: 0.0, y: 0.0 }
    }

    /// Tamanho da área visível, em pixels do jogo (a tela é SCALE vezes maior).
    fn view_size() -> Vec2 {
        vec2(screen_width() / SCALE, screen_height() / SCALE)
    }

    /// Posição ideal da câmera para centralizar um ponto, presa ao mapa.
    fn target_for(center: Vec2, map_w: f32, map_h: f32) -> (f32, f32) {
        let v = Self::view_size();
        let x = (center.x - v.x / 2.0).clamp(0.0, (map_w - v.x).max(0.0));
        let y = (center.y - v.y / 2.0).clamp(0.0, (map_h - v.y).max(0.0));
        (x, y)
    }

    /// Posiciona a câmera direto no alvo (usado no início do jogo).
    pub fn snap(&mut self, center: Vec2, map_w: f32, map_h: f32) {
        let (x, y) = Self::target_for(center, map_w, map_h);
        self.x = x;
        self.y = y;
    }

    /// Aproxima a câmera do alvo suavemente.
    pub fn update(&mut self, center: Vec2, map_w: f32, map_h: f32, dt: f32) {
        let (tx, ty) = Self::target_for(center, map_w, map_h);
        let k = 1.0 - (-dt * 10.0).exp();
        self.x += (tx - self.x) * k;
        self.y += (ty - self.y) * k;

        // Garante que nunca saia do mapa, mesmo depois da suavização
        let v = Self::view_size();
        self.x = self.x.clamp(0.0, (map_w - v.x).max(0.0));
        self.y = self.y.clamp(0.0, (map_h - v.y).max(0.0));
    }

    /// Aplica a câmera para os próximos desenhos.
    pub fn apply(&self) {
        let v = Self::view_size();
        // Montada manualmente (sem Camera2D::from_display_rect): nesta versão do
        // macroquad aquela função exibe o mundo com o eixo Y invertido. Com zoom
        // positivo, +y do mundo aponta para baixo na tela, como no mapa.
        set_camera(&Camera2D {
            target: vec2(self.x + v.x / 2.0, self.y + v.y / 2.0),
            zoom: vec2(2.0 / v.x, 2.0 / v.y),
            ..Default::default()
        });
    }
}
