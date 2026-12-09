//! Ordem de uso recente das abas (MRU, "most recently used"), no estilo do Ctrl+Tab do Firefox.
//!
//! Estrutura: um `Vec` com os ids das abas, do mais recente (posição 0) ao mais antigo,
//! igual ao `_recentlyUsedTabs` (um array) do Firefox. Usar uma aba = tirar o id de onde
//! estiver e pôr na frente. É O(n), mas n é o número de abas abertas (dezenas, no máximo):
//! percorrer um vetor contíguo desse tamanho é mais rápido na prática que seguir ponteiros
//! de uma lista ligada, e não exige `unsafe` nem `Rc<RefCell<_>>`.

#[derive(Default, Debug)]
pub struct Recentes {
    ids: Vec<u64>,
}

impl Recentes {
    /// Marca a aba como a mais recente (insere se ainda não estiver na lista).
    pub fn tocar(&mut self, id: u64) {
        if self.ids.first() == Some(&id) {
            return; // caso comum (a mesma aba quadro após quadro): nada a fazer
        }
        self.remover(id);
        self.ids.insert(0, id);
    }

    pub fn remover(&mut self, id: u64) {
        if let Some(i) = self.ids.iter().position(|&x| x == id) {
            self.ids.remove(i);
        }
    }

    pub fn ids(&self) -> &[u64] {
        &self.ids
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }
}

/// Estado enquanto o Ctrl está segurado e o usuário aperta Tab.
/// A lista de recentes NÃO muda durante o ciclo (só ao soltar o Ctrl), como no Firefox:
/// por isso Ctrl+Tab rápido sempre volta para a aba anterior.
#[derive(Debug, Clone, Copy)]
pub struct Ciclo {
    /// Posição destacada dentro de `Recentes::ids()`.
    pub indice: usize,
    /// Quando o ciclo começou (segundos, relógio do egui), para o atraso do painel.
    pub inicio: f64,
}

impl Ciclo {
    /// Primeiro Ctrl+Tab: destaca a aba usada antes da atual (posição 1).
    /// Com Shift, começa pela mais antiga (a última da lista).
    pub fn iniciar(n: usize, para_tras: bool, agora: f64) -> Option<Self> {
        if n < 2 {
            return None;
        }
        let indice = if para_tras { n - 1 } else { 1 };
        Some(Self { indice, inicio: agora })
    }

    /// Tab seguintes com o Ctrl ainda segurado: avança (ou volta, com Shift), dando a volta.
    pub fn avancar(&mut self, n: usize, para_tras: bool) {
        if n == 0 {
            return;
        }
        self.indice = if para_tras { (self.indice + n - 1) % n } else { (self.indice + 1) % n };
    }

    /// Ajusta o destaque depois que uma aba saiu da lista durante o ciclo.
    pub fn apos_remocao(&mut self, n: usize) {
        if n == 0 {
            self.indice = 0;
        } else if self.indice >= n {
            self.indice = n - 1;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn com(ids: &[u64]) -> Recentes {
        let mut r = Recentes::default();
        for &id in ids.iter().rev() {
            r.tocar(id);
        }
        r
    }

    #[test]
    fn tocar_move_para_frente() {
        let mut r = com(&[1, 2, 3]);
        r.tocar(3);
        assert_eq!(r.ids(), &[3, 1, 2]);
        r.tocar(3);
        assert_eq!(r.ids(), &[3, 1, 2]);
        r.tocar(9);
        assert_eq!(r.ids(), &[9, 3, 1, 2]);
    }

    #[test]
    fn remover() {
        let mut r = com(&[1, 2, 3]);
        r.remover(2);
        assert_eq!(r.ids(), &[1, 3]);
        r.remover(42);
        assert_eq!(r.ids(), &[1, 3]);
    }

    #[test]
    fn ctrl_tab_rapido_alterna_entre_as_duas_ultimas() {
        let mut r = com(&[1, 2, 3]); // aba 1 ativa, 2 usada antes
        for esperado in [2, 1, 2] {
            let c = Ciclo::iniciar(r.len(), false, 0.0).unwrap();
            let escolhida = r.ids()[c.indice];
            assert_eq!(escolhida, esperado);
            r.tocar(escolhida); // soltar o Ctrl confirma
        }
    }

    #[test]
    fn segurar_ctrl_percorre_e_da_a_volta() {
        let r = com(&[1, 2, 3]);
        let mut c = Ciclo::iniciar(r.len(), false, 0.0).unwrap();
        let mut vistos = vec![r.ids()[c.indice]];
        for _ in 0..3 {
            c.avancar(r.len(), false);
            vistos.push(r.ids()[c.indice]);
        }
        assert_eq!(vistos, [2, 3, 1, 2]);
        c.avancar(r.len(), true);
        assert_eq!(r.ids()[c.indice], 1);
    }

    #[test]
    fn shift_comeca_pela_mais_antiga() {
        let c = Ciclo::iniciar(3, true, 0.0).unwrap();
        assert_eq!(c.indice, 2);
        assert!(Ciclo::iniciar(1, false, 0.0).is_none());
    }

    #[test]
    fn remocao_durante_ciclo() {
        let mut c = Ciclo { indice: 2, inicio: 0.0 };
        c.apos_remocao(2);
        assert_eq!(c.indice, 1);
    }
}
