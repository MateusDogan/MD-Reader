//! Histórico de navegação entre abas, para os botões Voltar e Avançar (como num navegador).

const LIMITE: usize = 200;

#[derive(Default, Debug)]
pub struct Historico {
    ids: Vec<u64>,
    /// Posição atual em `ids`.
    pos: usize,
}

impl Historico {
    fn atual(&self) -> Option<u64> {
        self.ids.get(self.pos).copied()
    }

    /// Registra a ida para uma aba. Descarta o "avançar" (como num navegador).
    /// Não faz nada se a aba já é a posição atual, o que também cobre Voltar/Avançar.
    pub fn visitar(&mut self, id: u64) {
        if self.atual() == Some(id) {
            return;
        }
        if !self.ids.is_empty() {
            self.ids.truncate(self.pos + 1);
        }
        self.ids.push(id);
        if self.ids.len() > LIMITE {
            self.ids.remove(0);
        }
        self.pos = self.ids.len() - 1;
    }

    pub fn pode_voltar(&self) -> bool {
        self.pos > 0
    }

    pub fn pode_avancar(&self) -> bool {
        self.pos + 1 < self.ids.len()
    }

    pub fn voltar(&mut self) -> Option<u64> {
        if !self.pode_voltar() {
            return None;
        }
        self.pos -= 1;
        self.atual()
    }

    pub fn avancar(&mut self) -> Option<u64> {
        if !self.pode_avancar() {
            return None;
        }
        self.pos += 1;
        self.atual()
    }

    /// Tira uma aba fechada do histórico, juntando entradas repetidas que ficarem lado a lado.
    pub fn remover(&mut self, id: u64) {
        let mut novos: Vec<u64> = Vec::with_capacity(self.ids.len());
        let mut nova_pos = 0;
        for (i, &x) in self.ids.iter().enumerate() {
            if x != id && novos.last() != Some(&x) {
                novos.push(x);
            }
            if i == self.pos {
                nova_pos = novos.len().saturating_sub(1);
            }
        }
        self.ids = novos;
        self.pos = nova_pos.min(self.ids.len().saturating_sub(1));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn com(ids: &[u64]) -> Historico {
        let mut h = Historico::default();
        for &i in ids {
            h.visitar(i);
        }
        h
    }

    #[test]
    fn voltar_e_avancar() {
        let mut h = com(&[1, 2, 3]);
        assert_eq!(h.voltar(), Some(2));
        assert_eq!(h.voltar(), Some(1));
        assert_eq!(h.voltar(), None);
        assert_eq!(h.avancar(), Some(2));
        h.visitar(2); // o app chama visitar após navegar: não pode mexer no histórico
        assert_eq!(h.avancar(), Some(3));
    }

    #[test]
    fn visitar_descarta_o_avancar() {
        let mut h = com(&[1, 2, 3]);
        h.voltar();
        h.visitar(4);
        assert!(!h.pode_avancar());
        assert_eq!(h.voltar(), Some(2));
    }

    #[test]
    fn remover_junta_repetidos() {
        let mut h = com(&[1, 2, 1, 3]);
        h.remover(2);
        assert_eq!(h.ids, vec![1, 3]);
        assert_eq!(h.atual(), Some(3));
        assert_eq!(h.voltar(), Some(1));
    }

    #[test]
    fn remover_a_atual() {
        let mut h = com(&[1, 2, 3]);
        h.voltar(); // em 2
        h.remover(2);
        assert_eq!(h.atual(), Some(1));
        assert_eq!(h.avancar(), Some(3));
    }
}
