//! Tela de título: o nome do jogo em pixel art sobre uma sala de masmorra
//! animada, desenhada por código. Primeiro "Pressione qualquer tecla"; depois
//! o menu com Carregar Jogo, Novo Jogo, Configurações e Sair.

use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleAction {
    Load,
    New,
    Settings,
    Quit,
}

pub const TITLE_OPTIONS: &[&str] = &["Carregar Jogo", "Novo Jogo", "Configurações", "Sair"];

// Fonte de pixels 5×7 com as letras do nome.
const GLYPHS: &[(&str, [&str; 7])] = &[
    ("R", ["XXXX.", "X...X", "X...X", "XXXX.", "X.X..", "X..X.", "X...X"]),
    ("E", ["XXXXX", "X....", "X....", "XXXX.", "X....", "X....", "XXXXX"]),
    ("I", ["XXXXX", "..X..", "..X..", "..X..", "..X..", "..X..", "XXXXX"]),
    ("N", ["X...X", "XX..X", "X.X.X", "X.X.X", "X..XX", "X...X", "X...X"]),
    ("O", [".XXX.", "X...X", "X...X", "X...X", "X...X", "X...X", ".XXX."]),
    ("P", ["XXXX.", "X...X", "X...X", "XXXX.", "X....", "X....", "X...."]),
    ("X", ["X...X", "X...X", ".X.X.", "..X..", ".X.X.", "X...X", "X...X"]),
    ("L", ["X....", "X....", "X....", "X....", "X....", "X....", "XXXXX"]),
];

const TOP: Color = Color::new(1.0, 0.96, 0.93, 1.0);
const MID: Color = Color::new(1.0, 0.74, 0.68, 1.0);
const BOTTOM: Color = Color::new(0.60, 0.52, 0.62, 1.0);
const OUTLINE: Color = Color::new(0.17, 0.10, 0.19, 1.0);

struct Ember {
    x: f32,
    y: f32,
    vy: f32,
    drift: f32,
    life: f32,
    max_life: f32,
}

pub struct Title {
    /// `false` enquanto mostra "Pressione qualquer tecla".
    pub menu_visible: bool,
    pub selected: usize,
    time: f32,
    embers: Vec<Ember>,
}

fn glyph(ch: char) -> Option<&'static [&'static str; 7]> {
    GLYPHS
        .iter()
        .find(|(letter, _)| letter.chars().next() == Some(ch))
        .map(|(_, rows)| rows)
}

fn rgb(hex: u32) -> Color {
    Color::from_rgba((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

/// Interpolação entre duas cores (0 = a, 1 = b).
fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// Hash determinístico pequeno, para variar os tijolos e as chamas.
fn hash(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(37_476_1393) ^ (b as u32).wrapping_mul(66_826_5263);
    h ^= h >> 13;
    h.wrapping_mul(1_274_126_177)
}

fn columns(word: &str) -> usize {
    word.chars().count() * 6 - 1
}

/// Desenha uma palavra em letras de pixel com sombra, contorno e gradiente.
fn draw_word(word: &str, cx: f32, top: f32, scale: f32) {
    let left = cx - columns(word) as f32 * scale / 2.0;
    let outline = (scale * 0.22).max(2.0);

    // Três passadas: sombra, contorno e preenchimento com gradiente por linha
    for pass in 0..3 {
        for (i, ch) in word.chars().enumerate() {
            let Some(rows) = glyph(ch) else { continue };
            for (row, line) in rows.iter().enumerate() {
                let t = row as f32 / 6.0;
                let fill = if t < 0.5 {
                    mix(TOP, MID, t * 2.0)
                } else {
                    mix(MID, BOTTOM, (t - 0.5) * 2.0)
                };
                for (col, c) in line.chars().enumerate() {
                    if c != 'X' {
                        continue;
                    }
                    let x = left + (i as f32 * 6.0 + col as f32) * scale;
                    let y = top + row as f32 * scale;
                    match pass {
                        0 => draw_rectangle(
                            x + outline * 1.4,
                            y + outline * 1.4,
                            scale + outline * 2.0,
                            scale + outline * 2.0,
                            Color::new(0.0, 0.0, 0.0, 0.55),
                        ),
                        1 => draw_rectangle(
                            x - outline,
                            y - outline,
                            scale + outline * 2.0,
                            scale + outline * 2.0,
                            OUTLINE,
                        ),
                        _ => draw_rectangle(x, y, scale, scale, fill),
                    }
                }
            }
        }
    }
}

/// Abertura em arco (corpo reto e topo semicircular por faixas).
fn arch(cx: f32, base_y: f32, w: f32, h: f32, color: Color) {
    let r = w / 2.0;
    draw_rectangle(cx - r, base_y - h + r, w, h - r, color);
    let steps = 14;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let dy = t * r;
        let half = (r * r - dy * dy).sqrt();
        let strip = r / steps as f32 + 0.6;
        draw_rectangle(cx - half, base_y - h + r - dy - strip, half * 2.0, strip, color);
    }
}

impl Title {
    pub fn new() -> Self {
        Title {
            menu_visible: false,
            selected: 0,
            time: 0.0,
            embers: Vec::new(),
        }
    }

    /// Atualiza a tela. Devolve a ação escolhida no menu, se houver.
    pub fn update(
        &mut self,
        dt: f32,
        up: bool,
        down: bool,
        confirm: bool,
        back: bool,
        any_key: bool,
    ) -> Option<TitleAction> {
        self.time += dt;

        // Brasas subindo do fogo
        if macroquad::rand::gen_range(0, 100) < (dt * 900.0) as i32 {
            self.embers.push(Ember {
                x: macroquad::rand::gen_range(-0.11, 0.11),
                y: macroquad::rand::gen_range(0.0, 0.03),
                vy: macroquad::rand::gen_range(0.05, 0.14),
                drift: macroquad::rand::gen_range(0.0, 6.28),
                life: 0.0,
                max_life: macroquad::rand::gen_range(1.4, 3.0),
            });
        }
        for ember in &mut self.embers {
            ember.life += dt;
            ember.y -= ember.vy * dt;
        }
        self.embers.retain(|ember| ember.life < ember.max_life);

        if !self.menu_visible {
            if any_key {
                self.menu_visible = true;
                self.selected = 0;
            }
            return None;
        }
        if back {
            self.menu_visible = false;
            return None;
        }
        if up {
            self.selected = (self.selected + TITLE_OPTIONS.len() - 1) % TITLE_OPTIONS.len();
        }
        if down {
            self.selected = (self.selected + 1) % TITLE_OPTIONS.len();
        }
        if confirm {
            return Some(match self.selected {
                0 => TitleAction::Load,
                1 => TitleAction::New,
                2 => TitleAction::Settings,
                _ => TitleAction::Quit,
            });
        }
        None
    }

    pub fn draw(&self, sw: f32, sh: f32) {
        self.draw_scene(sw, sh);

        // Nome do jogo em duas linhas, ocupando quase metade da altura
        let scale = (sh * 0.45 / 15.0).min(sw * 0.85 / 29.0);
        let top = sh * 0.05;
        draw_word("REINO", sw / 2.0, top, scale);
        draw_word("PIXEL", sw / 2.0, top + 8.0 * scale, scale);
        let tag_y = top + 15.0 * scale + sh * 0.01;
        draw_text_centered(
            "As escolhas têm consequências.",
            sw / 2.0,
            tag_y,
            (sh * 0.03).clamp(14.0, 20.0),
            Color::new(0.78, 0.74, 0.80, 0.9),
        );

        if !self.menu_visible {
            // "Pressione qualquer tecla" piscando
            let alpha = 0.45 + 0.55 * (0.5 + 0.5 * (self.time * 3.0).sin());
            draw_text_centered(
                "Pressione qualquer tecla",
                sw / 2.0,
                sh - sh * 0.11,
                (sh * 0.035).clamp(16.0, 22.0),
                Color::new(0.95, 0.93, 0.95, alpha),
            );
            return;
        }

        // Menu, sobre a cena levemente escurecida
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.35));
        let size = (sh * 0.042).clamp(18.0, 26.0);
        let row_h = size * 1.8;
        let base_y = sh * 0.64;
        let panel_w = (sw * 0.42).min(size * 13.0);
        for (i, option) in TITLE_OPTIONS.iter().enumerate() {
            let y = base_y + i as f32 * row_h;
            if i == self.selected {
                draw_rectangle(
                    sw / 2.0 - panel_w / 2.0,
                    y - size * 0.35,
                    panel_w,
                    row_h * 0.9,
                    Color::new(1.0, 0.75, 0.6, 0.14),
                );
                let marker = ">";
                let mw = measure_text(marker, None, size as u16, 1.0).width;
                let ow = measure_text(option, None, size as u16, 1.0).width;
                draw_text(
                    marker,
                    sw / 2.0 - ow / 2.0 - mw - size * 0.6,
                    y + size * 0.75,
                    size,
                    Color::new(1.0, 0.74, 0.68, 1.0),
                );
            }
            draw_text_centered(
                option,
                sw / 2.0,
                y,
                size,
                if i == self.selected { Color::new(1.0, 0.96, 0.93, 1.0) } else { Color::new(0.80, 0.76, 0.84, 1.0) },
            );
        }
    }

    /// Sala de masmorra: tijolos, chão, pilares, arco com fogo e uma criatura.
    fn draw_scene(&self, sw: f32, sh: f32) {
        let floor_y = sh * 0.70;
        let brick_w = (sw / 34.0).max(20.0);
        let brick_h = brick_w * 0.42;

        // Parede de tijolos escuros
        let mut row = 0;
        let mut y = 0.0;
        while y < floor_y {
            let offset = if row % 2 == 0 { 0.0 } else { brick_w * 0.5 };
            let mut x = -offset;
            while x < sw {
                let shade = hash(x as i32, row) % 5;
                let color = match shade {
                    0 => 0x242838,
                    1 => 0x1c1f2e,
                    2 => 0x202335,
                    3 => 0x1a1d2b,
                    _ => 0x1e2130,
                };
                draw_rectangle(x + 1.0, y + 1.0, brick_w - 2.0, brick_h - 2.0, rgb(color));
                x += brick_w;
            }
            y += brick_h;
            row += 1;
        }

        // Chão de pedra
        let tile_w = brick_w * 1.7;
        let tile_h = brick_h * 1.4;
        row = 0;
        y = floor_y;
        while y < sh {
            let offset = if row % 2 == 0 { 0.0 } else { tile_w * 0.5 };
            let mut x = -offset;
            while x < sw {
                let shade = hash(x as i32, row + 100) % 4;
                let color = match shade {
                    0 => 0x2c2a3c,
                    1 => 0x262436,
                    2 => 0x2f2d40,
                    _ => 0x282638,
                };
                draw_rectangle(x + 1.0, y + 1.0, tile_w - 2.0, tile_h - 2.0, rgb(color));
                x += tile_w;
            }
            y += tile_h;
            row += 1;
        }

        // Pilares laterais
        for px in [sw * 0.09, sw * 0.85] {
            let pw = sw * 0.06;
            let top = sh * 0.08;
            draw_rectangle(px, top, pw, floor_y - top, rgb(0x3b3c4e));
            draw_rectangle(px + pw * 0.30, top, pw * 0.40, floor_y - top, rgb(0x4b4c60));
            draw_rectangle(px + pw * 0.76, top, pw * 0.24, floor_y - top, rgb(0x2a2b3b));
            draw_rectangle(px - pw * 0.18, top - sh * 0.035, pw * 1.36, sh * 0.04, rgb(0x515267));
            draw_rectangle(px - pw * 0.18, floor_y - sh * 0.03, pw * 1.36, sh * 0.03, rgb(0x515267));
        }

        // Arco central: moldura, abertura escura e brilho do fogo
        let aw = sw * 0.26;
        let ah = sh * 0.40;
        arch(sw / 2.0, floor_y, aw + sw * 0.03, ah + sw * 0.015, rgb(0x35364a));
        arch(sw / 2.0, floor_y, aw, ah, rgb(0x0b0812));
        let cx = sw / 2.0;
        let gy = floor_y - sh * 0.10;
        for i in (1..=10).rev() {
            let t = i as f32 / 10.0;
            draw_circle(cx, gy, sw * 0.17 * t, Color::new(1.0, 0.32, 0.08, 0.03));
        }
        for i in (1..=8).rev() {
            let t = i as f32 / 8.0;
            draw_circle(cx, gy + sh * 0.03, sw * 0.10 * t, Color::new(1.0, 0.58, 0.12, 0.05));
        }

        // Chamas na base do arco
        let cols = 16;
        let fw = aw / cols as f32;
        for i in 0..cols {
            let x = cx - aw / 2.0 + i as f32 * fw + fw * 0.25;
            let n = hash(i, 7) % 100;
            let wave = 0.5 + 0.5 * (self.time * 6.0 + i as f32 * 1.7 + n as f32 * 0.05).sin();
            let h = sh * 0.045 + sh * 0.05 * wave;
            draw_rectangle(x, floor_y - h, fw * 0.5, h, rgb(0xff6a1a));
            draw_rectangle(x + fw * 0.08, floor_y - h * 0.62, fw * 0.34, h * 0.62, rgb(0xffb13a));
            draw_rectangle(x + fw * 0.15, floor_y - h * 0.30, fw * 0.20, h * 0.30, rgb(0xffe27a));
        }

        // Criatura de olhos acesos diante do fogo
        let br = sw * 0.034;
        let by = floor_y - sh * 0.13;
        draw_circle(cx, by + br * 0.9, br * 1.15, rgb(0x08060c));
        draw_circle(cx, by, br, rgb(0x08060c));
        draw_triangle(
            vec2(cx - br * 0.95, by - br * 0.45),
            vec2(cx - br * 0.25, by - br * 0.60),
            vec2(cx - br * 0.80, by - br * 1.70),
            rgb(0x08060c),
        );
        draw_triangle(
            vec2(cx + br * 0.95, by - br * 0.45),
            vec2(cx + br * 0.25, by - br * 0.60),
            vec2(cx + br * 0.80, by - br * 1.70),
            rgb(0x08060c),
        );
        if (self.time % 3.4) > 0.14 {
            let eye = rgb(0xffa030);
            draw_rectangle(cx - br * 0.55, by - br * 0.12, br * 0.28, br * 0.18, eye);
            draw_rectangle(cx + br * 0.27, by - br * 0.12, br * 0.28, br * 0.18, eye);
        }

        // Brasas subindo
        for ember in &self.embers {
            let alpha = 1.0 - ember.life / ember.max_life;
            let ex = cx + ember.x * sw + (ember.drift + ember.life * 3.0).sin() * sw * 0.006;
            let ey = floor_y - ember.y * sh - sh * 0.04;
            draw_rectangle(ex, ey, 3.0, 3.0, Color::new(1.0, 0.7, 0.25, alpha * 0.9));
        }

        // Vinheta: bordas mais escuras
        for i in 0..5 {
            let a = 0.20 - i as f32 * 0.035;
            let w = sw * 0.05;
            draw_rectangle(i as f32 * w, 0.0, w, sh, Color::new(0.0, 0.0, 0.0, a));
            draw_rectangle(sw - (i + 1) as f32 * w, 0.0, w, sh, Color::new(0.0, 0.0, 0.0, a));
        }
        draw_rectangle(0.0, 0.0, sw, sh * 0.06, Color::new(0.0, 0.0, 0.0, 0.35));
    }
}

impl Default for Title {
    fn default() -> Self {
        Title::new()
    }
}

/// Texto centralizado em `cx`, com o topo em `top`.
fn draw_text_centered(text: &str, cx: f32, top: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, cx - d.width / 2.0, top + d.offset_y, size, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonte_cobre_o_nome_do_jogo() {
        for word in ["REINO", "PIXEL"] {
            for ch in word.chars() {
                assert!(glyph(ch).is_some(), "letra {} sem glifo", ch);
            }
            assert_eq!(columns(word), 29);
        }
        for rows in GLYPHS {
            assert_eq!(rows.1.len(), 7);
            for row in rows.1 {
                assert_eq!(row.len(), 5, "glifo {} com largura errada", rows.0);
            }
        }
    }
}
