//! Rolagem pela rodinha do mouse.
//!
//! O que um registro da rodinha do usuário mostrou (2026-12-10): girando rápido, os eventos chegam a
//! cada quadro; com a roda girando sozinha (roda livre), o driver manda um pacote grande a cada
//! ~133 ms (−60, −45, −36… linhas). O egui espalha cada evento por ~0,1 s e para; entregar de uma vez
//! dá um salto e depois a tela fica parada. Aqui cada pacote é espalhado, em velocidade constante,
//! pelo intervalo entre os eventos: a tela anda sem parar enquanto os pacotes chegam e, quando eles
//! chegam a cada quadro, a distância sai no mesmo quadro (para junto com a rodinha).

use eframe::egui::Vec2;

/// Tempo para espalhar o primeiro evento depois de uma pausa (um clique sozinho).
const PRIMEIRO: f32 = 0.08;
/// Intervalo máximo entre eventos da mesma rolagem; acima disso conta como pausa.
const PAUSA: f32 = 0.25;

#[derive(Default)]
pub struct Rodinha {
    pendente: Vec2,
    /// Pixels por segundo.
    velocidade: Vec2,
    ultimo_evento: Option<f64>,
    ultimo_quadro: Option<f64>,
}

impl Rodinha {
    /// Um quadro: `t` em segundos e `chegou` a distância (px) dos eventos deste quadro.
    /// Devolve quanto rolar agora.
    pub fn passo(&mut self, t: f64, chegou: Vec2) -> Vec2 {
        // Parado, não há quadro anterior que conte (o app não redesenha sem eventos).
        let dt = match self.ultimo_quadro {
            Some(q) if self.rolando() => ((t - q) as f32).clamp(0.001, 0.1),
            _ => 1.0 / 60.0,
        };
        self.ultimo_quadro = Some(t);
        if chegou != Vec2::ZERO {
            let intervalo = match self.ultimo_evento {
                Some(e) if ((t - e) as f32) < PAUSA => ((t - e) as f32).max(dt),
                _ => PRIMEIRO,
            };
            self.ultimo_evento = Some(t);
            self.pendente += chegou;
            self.velocidade = self.pendente / intervalo;
        }
        let agora = self.velocidade * dt;
        if self.pendente.length() < 0.5 || agora.length() >= self.pendente.length() || agora.dot(self.pendente) <= 0.0 {
            let tudo = self.pendente;
            self.pendente = Vec2::ZERO;
            return tudo;
        }
        self.pendente -= agora;
        agora
    }

    pub fn rolando(&self) -> bool {
        self.pendente != Vec2::ZERO
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use eframe::egui::vec2;

    const QUADRO: f64 = 1.0 / 60.0;

    #[test]
    fn eventos_a_cada_quadro_param_junto_com_a_rodinha() {
        let mut r = Rodinha::default();
        let mut t = 0.0;
        for _ in 0..20 {
            r.passo(t, vec2(0.0, -120.0));
            t += QUADRO;
        }
        // o último evento chegou no quadro anterior: quase nada sobra
        let mut depois = 0.0;
        while r.rolando() {
            depois += r.passo(t, Vec2::ZERO).length();
            t += QUADRO;
        }
        assert!(depois <= 1.0, "andou {depois} px depois de parar");
    }

    #[test]
    fn pacotes_espacados_andam_sem_parar() {
        // pacotes de 1200 px a cada 8 quadros (~133 ms), como a roda livre
        let mut r = Rodinha::default();
        let mut t = 0.0;
        let mut passos = Vec::new();
        for i in 0..64 {
            let chegou = if i % 8 == 0 { vec2(0.0, -1200.0) } else { Vec2::ZERO };
            passos.push(r.passo(t, chegou).length());
            t += QUADRO;
        }
        // depois do segundo pacote (quando o intervalo já é conhecido), nenhum quadro fica parado
        // e nenhum anda mais que o dobro da média
        let resto = &passos[8..];
        let media = resto.iter().sum::<f32>() / resto.len() as f32;
        for (i, p) in resto.iter().enumerate() {
            assert!(*p > 0.0, "quadro {} parado", i + 8);
            assert!(*p <= media * 2.0, "quadro {} andou {p} (média {media})", i + 8);
        }
    }

}
