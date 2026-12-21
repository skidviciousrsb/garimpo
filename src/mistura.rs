//! Ordem da página inicial: muda a cada visita, como nas plataformas de vídeo.
//!
//! Cada visita tem uma "semente". Com a mesma semente a ordem não muda (voltar de um
//! vídeo não embaralha a tela); com semente nova, a ordem é outra. Pesam na ordem:
//! a nota da IA, se o vídeo chegou há pouco, quantas vezes ele já apareceu no alto
//! sem ser aberto e um sorteio. Depois, a lista é espaçada para não juntar dois
//! vídeos do mesmo assunto, nem do mesmo canal, em seguida.

use crate::db::Cartao;
use std::collections::HashMap;

/// O que a mistura sabe de cada vídeo além do cartão.
#[derive(Debug, Clone, Copy, Default)]
pub struct Peso {
    /// Visitas anteriores em que o vídeo apareceu no alto da tela.
    pub exibido: u32,
    /// Horas desde que a IA aprovou o vídeo.
    pub horas: f64,
}

/// Sorteio que depende só da semente e do vídeo: repetir dá o mesmo número.
pub fn sorteio(semente: u64, id: &str) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ semente;
    for b in id.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // splitmix64, para espalhar bem os bits.
    h = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn pontos(c: &Cartao, p: Peso, semente: u64) -> f64 {
    let novidade = if p.horas < 24.0 {
        1.5
    } else if p.horas < 72.0 {
        0.7
    } else {
        0.0
    };
    c.nota as f64 + novidade - 0.8 * p.exibido.min(5) as f64 + 3.0 * sorteio(semente, &c.id)
}

/// Põe a lista na ordem desta visita.
pub fn misturar(cartoes: &mut Vec<Cartao>, pesos: &HashMap<String, Peso>, semente: u64) {
    let mut com_pontos: Vec<(f64, Cartao)> = cartoes
        .drain(..)
        .map(|c| (pontos(&c, pesos.get(&c.id).copied().unwrap_or_default(), semente), c))
        .collect();
    com_pontos.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    let mut resto: Vec<Cartao> = com_pontos.into_iter().map(|(_, c)| c).collect();

    // Espaçar: o próximo é o melhor que não repete o assunto do anterior nem o canal
    // dos três anteriores. Sem opção, vai o melhor que sobrou.
    while !resto.is_empty() {
        let n = cartoes.len();
        let ultimo_tema = cartoes.last().map(|x| x.tema.clone());
        let canais: Vec<&str> = cartoes[n.saturating_sub(3)..].iter().map(|x| x.canal_id.as_str()).collect();
        let ok = |c: &Cartao| ultimo_tema.as_deref() != Some(c.tema.as_str()) && !canais.contains(&c.canal_id.as_str());
        let i = resto.iter().position(ok).unwrap_or(0);
        cartoes.push(resto.remove(i));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cartao(id: &str, tema: &str, canal: &str, nota: i64) -> Cartao {
        Cartao {
            id: id.into(),
            titulo: id.into(),
            canal: canal.into(),
            canal_id: canal.into(),
            duracao: 600,
            tema: tema.into(),
            nota,
            resumo: String::new(),
            porque: String::new(),
            idioma: "pt".into(),
            opiniao: None,
            views: 1000,
            publicado: None,
            avatar: None,
            visto: 0,
            favorito: false,
        }
    }

    fn lista() -> Vec<Cartao> {
        let temas = ["Motos", "Carros", "Ciência"];
        (0..30)
            .map(|i| cartao(&format!("v{i:02}"), temas[i % 3], &format!("canal{}", i % 7), 7 + (i % 3) as i64))
            .collect()
    }

    fn ordem(semente: u64, pesos: &HashMap<String, Peso>) -> Vec<String> {
        let mut l = lista();
        misturar(&mut l, pesos, semente);
        l.into_iter().map(|c| c.id).collect()
    }

    #[test]
    fn mesma_semente_mesma_ordem_e_outra_semente_muda() {
        let p = HashMap::new();
        assert_eq!(ordem(42, &p), ordem(42, &p));
        assert_ne!(ordem(42, &p)[..8], ordem(43, &p)[..8]);
        // Ninguém some nem se repete.
        let mut o = ordem(7, &p);
        o.sort();
        assert_eq!(o, lista().into_iter().map(|c| c.id).collect::<Vec<_>>());
    }

    #[test]
    fn espaca_assuntos() {
        // Motos tem nota maior; mesmo assim os Filmes entram intercalados.
        let mut l: Vec<Cartao> = (0..12).map(|i| cartao(&format!("m{i}"), "Motos", &format!("c{i}"), 10)).collect();
        l.extend((0..6).map(|i| cartao(&format!("f{i}"), "Filmes", &format!("d{i}"), 7)));
        misturar(&mut l, &HashMap::new(), 1);
        for t in l[..12].windows(2) {
            assert_ne!(t[0].tema, t[1].tema, "dois seguidos: {} {}", t[0].id, t[1].id);
        }
    }

    #[test]
    fn ja_exibido_cai_e_novo_sobe() {
        let mut l = vec![cartao("velho", "Motos", "a", 9), cartao("novo", "Carros", "b", 7)];
        let mut p = HashMap::new();
        p.insert("velho".to_string(), Peso { exibido: 5, horas: 200.0 });
        p.insert("novo".to_string(), Peso { exibido: 0, horas: 2.0 });
        // velho: 9 - 4 + sorteio*3 (no máx. 8); novo: 7 + 1,5 + sorteio*3 (no mín. 8,5).
        misturar(&mut l, &p, 99);
        assert_eq!(l[0].id, "novo");
    }
}
