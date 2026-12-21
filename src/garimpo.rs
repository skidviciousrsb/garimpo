//! Uma rodada: coletar vídeos novos, filtrar o óbvio sem gastar IA, e julgar o resto.

use crate::config::Config;
use crate::db::{Banco, VideoNovo};
use crate::juiz::{Entrada, Juiz};
use crate::youtube::{Achado, YouTube, encurtar};
use anyhow::Result;

pub async fn coletar(cfg: &Config, banco: &Banco, yt: &YouTube) -> Result<usize> {
    let mut novos = 0;
    let mut erros = 0;

    if cfg.temas.is_empty() {
        eprintln!("nenhum tema escolhido: abra a tela e escolha os assuntos / no topics yet: open the page and pick some");
    }
    // 1. Buscas por tema, em cada idioma escolhido. A cada rodada a busca muda de
    //    jeito (relevantes, mais novos, página seguinte), para trazer vídeos que
    //    ainda não passaram pela IA.
    let rodada: u64 = banco.ajuste("rodada")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    banco.definir_ajuste("rodada", &(rodada + 1).to_string())?;
    let jeito = (rodada % 3) as u8;
    for tema in &cfg.temas {
        for (idioma, buscas) in &tema.buscas {
            // "*": assunto escrito pela pessoa, com palavras em qualquer idioma.
            let livre = idioma == "*";
            if !livre && !cfg.filtro.idiomas.is_empty() && !cfg.filtro.idiomas.contains(idioma) {
                continue;
            }
            let lingua_busca = if livre { cfg.filtro.idiomas.first().unwrap_or(&cfg.geral.lingua) } else { idioma };
            let idioma_video = if livre { "?" } else { idioma.as_str() };
            for texto in buscas {
                match yt.buscar(texto, lingua_busca, &cfg.geral.periodo, cfg.geral.resultados_por_busca, jeito).await {
                    Ok(achados) => novos += guardar(cfg, banco, &achados, &tema.nome, idioma_video, "busca")?,
                    Err(e) => {
                        erros += 1;
                        eprintln!("busca \"{texto}\": {e}");
                    }
                }
            }
        }
    }

    // 2. Canais que já mostraram qualidade: os vídeos novos deles entram direto.
    for (canal_id, _nome, tema) in banco.canais_bons()? {
        match yt.do_canal(&canal_id, cfg.geral.videos_por_canal).await {
            Ok(achados) => novos += guardar(cfg, banco, &achados, &tema, "?", "canal")?,
            Err(e) => {
                erros += 1;
                eprintln!("canal {canal_id}: {e}");
            }
        }
    }
    if erros > 0 {
        eprintln!("{erros} buscas falharam nesta rodada");
    }
    Ok(novos)
}

fn guardar(cfg: &Config, banco: &Banco, achados: &[Achado], tema: &str, idioma: &str, origem: &str) -> Result<usize> {
    let mut n = 0;
    for a in achados {
        let v = VideoNovo {
            id: a.id.clone(),
            titulo: a.titulo.clone(),
            canal: a.canal.clone(),
            canal_id: a.canal_id.clone(),
            duracao: a.duracao,
            views: a.views,
            tema: tema.to_string(),
            idioma: idioma.to_string(),
            origem: origem.to_string(),
        };
        if !banco.guardar_video(&v)? {
            continue;
        }
        n += 1;
        if let Some(motivo) = filtro_rapido(cfg, banco, a)? {
            banco.descartar(&a.id, &motivo)?;
        }
    }
    Ok(n)
}

/// Descarta sem gastar IA o que dá para ver só pelos dados da busca.
fn filtro_rapido(cfg: &Config, banco: &Banco, a: &Achado) -> Result<Option<String>> {
    if a.ao_vivo {
        return Ok(Some("ao vivo ou Shorts".into()));
    }
    if a.duracao > 0 && a.duracao < cfg.filtro.duracao_minima {
        return Ok(Some("curto demais".into()));
    }
    if a.duracao > cfg.filtro.duracao_maxima {
        return Ok(Some("longo demais".into()));
    }
    if banco.canal_bloqueado(&a.canal_id)? {
        return Ok(Some("canal bloqueado".into()));
    }
    let t = a.titulo.to_lowercase();
    if let Some(p) = cfg.filtro.titulo_proibido.iter().find(|p| t.contains(&p.to_lowercase())) {
        return Ok(Some(format!("título com \"{p}\"")));
    }
    if gritando(&a.titulo) {
        return Ok(Some("título gritando".into()));
    }
    Ok(None)
}

/// Título com quase tudo em maiúsculas ou cheio de exclamações.
fn gritando(titulo: &str) -> bool {
    if titulo.matches('!').count() >= 3 || titulo.contains("?!") {
        return true;
    }
    let palavras: Vec<&str> = titulo
        .split_whitespace()
        .filter(|p| p.chars().filter(|c| c.is_alphabetic()).count() >= 4)
        .collect();
    if palavras.len() < 3 {
        return false;
    }
    let caixa_alta = palavras
        .iter()
        .filter(|p| p.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase()))
        .count();
    caixa_alta * 100 / palavras.len() >= 60
}

pub struct Placar {
    /// Vídeos tirados da fila nesta vez (julgados, descartados ou com erro).
    pub vistos: usize,
    pub julgados: usize,
    pub aprovados: usize,
    pub custo: f64,
    pub parou_no_teto: bool,
}

/// `caixa` é o banco onde fica o gasto do mês (o do perfil principal, um teto só para todos).
pub async fn julgar(cfg: &Config, banco: &Banco, caixa: &Banco, yt: &YouTube, juiz: &Juiz, limite: usize) -> Result<Placar> {
    let mut p = Placar { vistos: 0, julgados: 0, aprovados: 0, custo: 0.0, parou_no_teto: false };
    let gostei = banco.exemplos(true, 15)?;
    let nao_gostei = banco.exemplos(false, 15)?;
    // Erro seguido demais (internet caiu, YouTube recusou, IA fora do ar): para a rodada
    // e deixa o resto na fila para a próxima, em vez de perder os vídeos.
    let mut erros_seguidos = 0;
    for v in banco.para_julgar(limite)? {
        if caixa.gasto_do_mes()? >= cfg.ia.teto_mensal_usd {
            p.parou_no_teto = true;
            break;
        }
        if erros_seguidos >= 5 {
            eprintln!("5 erros seguidos: paro aqui e tento na próxima rodada");
            break;
        }
        p.vistos += 1;
        let det = match yt.detalhes(&v.id).await {
            Ok(d) => d,
            Err(e) => {
                let msg = e.to_string();
                // Vídeo apagado, privado ou bloqueado não volta: sai da fila de vez.
                if ["unavailable", "private", "removed", "terminated", "members-only"]
                    .iter()
                    .any(|x| msg.to_lowercase().contains(x))
                {
                    banco.marcar_erro(&v.id, &msg)?;
                } else {
                    erros_seguidos += 1;
                    eprintln!("detalhes de {}: {msg}", v.id);
                }
                continue;
            }
        };
        if let Some(d) = det.publicado.as_deref() {
            banco.definir_publicado(&v.id, d)?;
        }
        if !det.titulo.is_empty() && det.titulo != v.titulo {
            // A busca pode trazer o título traduzido; vale o original.
            banco.definir_titulo(&v.id, &det.titulo)?;
        }
        let perfil_canal = match banco.perfil(&v.canal_id)? {
            Some(p) => Some(p),
            None => match yt.perfil_canal(&v.canal_id).await {
                Ok((n, m, avatar)) => {
                    banco.guardar_perfil(&v.canal_id, n, m, avatar.as_deref())?;
                    Some((n, m))
                }
                Err(_) => None,
            },
        };
        if let Some(l) = det.idioma_curto() {
            banco.definir_idioma(&v.id, &l)?;
            if !cfg.filtro.idiomas.is_empty() && !cfg.filtro.idiomas.iter().any(|x| x == &l) {
                banco.descartar(&v.id, &format!("idioma {l}"))?;
                continue;
            }
        }
        let legenda = det.legenda.as_deref().map(|l| encurtar(l, cfg.ia.palavras_da_legenda));
        let titulo = if det.titulo.is_empty() { v.titulo.clone() } else { det.titulo.clone() };
        let entrada = Entrada {
            titulo: &titulo,
            canal: &v.canal,
            duracao: v.duracao,
            views: v.views,
            publicado: det.publicado.as_deref(),
            idioma: det.idioma.as_deref(),
            descricao: &det.descricao,
            legenda: legenda.as_deref(),
            perfil_canal,
        };
        match juiz.julgar(&entrada, &gostei, &nao_gostei).await {
            Ok(r) => {
                erros_seguidos = 0;
                let x = &r.veredito;
                let mut nota = x.nota.min(10);
                if let Some((_, mediana)) = perfil_canal {
                    if mediana < cfg.filtro.mediana_minima_canal {
                        nota = nota.min(6);
                    }
                }
                // Cada IA escreve o tema de um jeito ("motos", "Motos", "Outro"):
                // vale o nome da lista, e na dúvida o tema da busca que achou o vídeo.
                let tema = cfg
                    .temas
                    .iter()
                    .find(|t| t.nome.to_lowercase() == x.tema.trim().to_lowercase())
                    .map(|t| t.nome.clone())
                    .or_else(|| cfg.temas.iter().find(|t| t.nome == v.tema).map(|t| t.nome.clone()))
                    .unwrap_or_else(|| x.tema.trim().to_string());
                banco.guardar_nota(
                    &v.id,
                    nota,
                    &tema,
                    &x.resumo,
                    &x.porque,
                    [x.caca_clique, x.desgraca, x.conselho_vazio, x.propaganda],
                    det.legenda.is_some(),
                    &cfg.ia.modelo,
                    r.custo,
                )?;
                caixa.somar_gasto(r.custo)?;
                p.julgados += 1;
                p.custo += r.custo;
                if nota >= cfg.ia.nota_minima {
                    p.aprovados += 1;
                }
                println!("{nota:>2}  {}  [{}]", titulo, v.canal);
            }
            Err(e) => {
                // Fica na fila: a próxima rodada tenta de novo.
                erros_seguidos += 1;
                eprintln!("IA falhou em {}: {e}", v.id);
            }
        }
    }
    Ok(p)
}

/// Busca a foto dos canais que já têm vídeo aprovado e ainda não têm foto.
pub async fn atualizar_canais(cfg: &Config, banco: &Banco, yt: &YouTube) -> Result<usize> {
    let mut n = 0;
    for canal_id in banco.canais_sem_avatar(cfg.ia.nota_minima)? {
        if let Ok((videos, mediana, avatar)) = yt.perfil_canal(&canal_id).await {
            banco.guardar_perfil(&canal_id, videos, mediana, avatar.as_deref())?;
            n += 1;
        }
    }
    Ok(n)
}
