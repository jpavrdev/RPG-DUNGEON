//! Câmera 2D que segue o jogador com suavização e respeita os limites do mapa.
//!
//! A escala dos pixels é um número inteiro escolhido para o cenário preencher
//! a janela em qualquer tamanho (normal ou tela cheia), mantendo pelo menos
//! 320×180 pixels de mundo visíveis. Quando a área visível fica maior que o
//! mapa, ele é centralizado em vez de encostar no canto.

use macroquad::prelude::*;

/// Pixels de mundo sempre visíveis, no mínimo (resolução clássica).
const MIN_VIEW: (f32, f32) = (320.0, 180.0);

/// Escala inteira dos pixels do mundo para o tamanho atual da janela.
pub fn world_scale() -> f32 {
    let (sw, sh) = (screen_width(), screen_height());
    let fit = (sw / MIN_VIEW.0).min(sh / MIN_VIEW.1).floor();
    fit.clamp(2.0, 8.0)
}

/// Limites da câmera para um mapa: quando a área visível é maior que o mapa,
/// mínimo e máximo coincidem (mapa centralizado).
fn limits(map_w: f32, map_h: f32, view: Vec2) -> (f32, f32, f32, f32) {
    let (min_x, max_x) = if view.x >= map_w {
        let c = (map_w - view.x) / 2.0;
        (c, c)
    } else {
        (0.0, map_w - view.x)
    };
    let (min_y, max_y) = if view.y >= map_h {
        let c = (map_h - view.y) / 2.0;
        (c, c)
    } else {
        (0.0, map_h - view.y)
    };
    (min_x, max_x, min_y, max_y)
}

pub struct Camera {
    pub x: f32,
    pub y: f32,
}

impl Camera {
    pub fn new() -> Self {
        Camera { x: 0.0, y: 0.0 }
    }

    /// Tamanho da área visível, em pixels do mundo.
    fn view_size() -> Vec2 {
        let scale = world_scale();
        vec2(screen_width() / scale, screen_height() / scale)
    }

    /// Posição ideal da câmera para centralizar um ponto, presa ao mapa.
    fn target_for(center: Vec2, map_w: f32, map_h: f32) -> (f32, f32) {
        let v = Self::view_size();
        let (min_x, max_x, min_y, max_y) = limits(map_w, map_h, v);
        let x = (center.x - v.x / 2.0).clamp(min_x, max_x);
        let y = (center.y - v.y / 2.0).clamp(min_y, max_y);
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
        let (min_x, max_x, min_y, max_y) = limits(map_w, map_h, Self::view_size());
        self.x = self.x.clamp(min_x, max_x);
        self.y = self.y.clamp(min_y, max_y);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limites_seguem_o_tamanho_da_area_visivel() {
        // Área menor que o mapa: a câmera desliza de 0 até mapa - área
        let (min_x, max_x, min_y, max_y) = limits(640.0, 416.0, vec2(320.0, 180.0));
        assert_eq!((min_x, max_x, min_y, max_y), (0.0, 320.0, 0.0, 236.0));

        // Área maior que o mapa em x: mapa centralizado (mínimo = máximo < 0)
        let (min_x, max_x, min_y, _) = limits(640.0, 416.0, vec2(800.0, 300.0));
        assert_eq!(min_x, max_x);
        assert_eq!(min_x, -80.0);
        assert_eq!(min_y, 0.0);

        // Área exatamente do tamanho do mapa: fica em 0
        let (min_x, max_x, _, _) = limits(640.0, 416.0, vec2(640.0, 416.0));
        assert_eq!((min_x, max_x), (0.0, 0.0));
    }
}
