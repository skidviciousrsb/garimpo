//! A tela: grade de vídeos aprovados, página do vídeo com player e próximos,
//! e as opiniões (gostei, não gostei, nunca mais este canal).

use crate::config::Config;
use crate::db::{Banco, Cartao};
use axum::{
    Form, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::{Arc, Mutex};

struct Estado {
    cfg: Config,
    banco: Mutex<Banco>,
}

type Compartilhado = Arc<Estado>;

pub async fn servir(cfg: Config, banco: Banco) -> anyhow::Result<()> {
    let endereco = cfg.web.endereco.clone();
    let estado = Arc::new(Estado { cfg, banco: Mutex::new(banco) });
    let app = Router::new()
        .route("/", get(inicio))
        .route("/ver/{id}", get(ver))
        .route("/opiniao", post(opiniao))
        .route("/bloquear", post(bloquear))
        .route("/estilo.css", get(estilo))
        .route("/app.js", get(app_js))
        .route("/marca.svg", get(marca))
        .with_state(estado)
        // Menos bytes na viagem longa (a tela pode estar do outro lado do mundo).
        .layer(tower_http::compression::CompressionLayer::new());
    let ouvinte = tokio::net::TcpListener::bind(&endereco).await?;
    println!("Garimpo aberto em http://{endereco}");
    axum::serve(ouvinte, app).await?;
    Ok(())
}

// ---------- páginas

#[derive(Deserialize)]
struct Filtro {
    tema: Option<String>,
    q: Option<String>,
}

async fn inicio(State(e): State<Compartilhado>, Query(f): Query<Filtro>) -> Response {
    let tema = f.tema.filter(|t| !t.is_empty());
    let busca = f.q.map(|q| q.trim().to_string()).filter(|q| !q.is_empty());
    let (cartoes, gasto, (_, _, julgados, esperando)) = {
        let b = e.banco.lock().unwrap();
        match (
            b.cartoes(e.cfg.ia.nota_minima, tema.as_deref(), false, busca.as_deref()),
            b.gasto_do_mes(),
            b.resumo(),
        ) {
            (Ok(c), Ok(g), Ok(r)) => (c, g, r),
            _ => return (StatusCode::INTERNAL_SERVER_ERROR, "erro no banco").into_response(),
        }
    };

    let mut chips = String::new();
    let chip = |nome: &str, valor: &str, ativo: bool| {
        format!(
            r#"<a class="chip{}" data-tema="{}" href="/{}"{}>{}</a>"#,
            if ativo { " ativo" } else { "" },
            esc(valor),
            if valor.is_empty() { String::new() } else { format!("?tema={}", urlencoding::encode(valor)) },
            if ativo { r#" aria-current="page""# } else { "" },
            esc(nome)
        )
    };
    chips.push_str(&chip("Tudo", "", tema.is_none()));
    for t in &e.cfg.temas {
        chips.push_str(&chip(&t.nome, &t.nome, tema.as_deref() == Some(t.nome.as_str())));
    }

    let volta = match (&tema, &busca) {
        (Some(t), _) => format!("/?tema={}", urlencoding::encode(t)),
        (None, Some(q)) => format!("/?q={}", urlencoding::encode(q)),
        _ => "/".to_string(),
    };
    let grade = if cartoes.is_empty() {
        let texto = if busca.is_some() { "Nada encontrado com essa busca." } else { "Nada novo por aqui agora." };
        format!(r#"<p class="vazio">{texto}</p>"#)
    } else {
        cartoes.iter().map(|c| cartao_grade(c, &volta)).collect::<Vec<_>>().join("\n")
    };

    // Os dados de cada vídeo vão junto com a página: abrir o vídeo, filtrar e opinar
    // acontecem na própria tela, sem nova viagem até o servidor.
    let dados: serde_json::Map<String, serde_json::Value> = cartoes
        .iter()
        .map(|c| {
            (
                c.id.clone(),
                serde_json::json!({
                    "titulo": c.titulo,
                    "canal": c.canal,
                    "canal_id": c.canal_id,
                    "tema": c.tema,
                    "idioma": nome_idioma(&c.idioma).trim_start_matches(" · "),
                    "meta": format!(
                        "{}{} · {} · nota {} de 10",
                        visualizacoes(c.views),
                        c.publicado.as_deref().map(|p| format!(" · {}", ha_quanto(p))).unwrap_or_default(),
                        duracao(c.duracao),
                        c.nota
                    ),
                    "resumo": c.resumo,
                    "porque": c.porque,
                }),
            )
        })
        .collect();
    let json = serde_json::to_string(&dados).unwrap_or_else(|_| "{}".into()).replace("</", "<\\/");

    let corpo = format!(
        r#"{topo}
<nav class="chips" aria-label="Temas">{chips}</nav>
<main class="grade">{grade}</main>
<p class="vazio" id="nada" hidden>Nada encontrado.</p>
<footer class="rodape">{julgados} vídeos avaliados pela IA · {esperando} na fila · gasto do mês US$ {gasto:.2} de {teto:.2}</footer>
{teatro}
<script type="application/json" id="dados">{json}</script>"#,
        topo = topo(busca.as_deref()),
        teto = e.cfg.ia.teto_mensal_usd,
        teatro = TEATRO.replace("{ic_gostei}", ICONE_GOSTEI).replace("{ic_nao}", ICONE_NAO_GOSTEI)
            .replace("{ic_bloq}", ICONE_BLOQUEAR).replace("{ic_abrir}", ICONE_ABRIR).replace("{ic_fechar}", ICONE_FECHAR),
    );
    Html(pagina("Garimpo", &corpo)).into_response()
}

async fn ver(State(e): State<Compartilhado>, Path(id): Path<String>) -> Response {
    if !id_valido(&id) {
        return (StatusCode::NOT_FOUND, "vídeo inválido").into_response();
    }
    let (cartao, proximos) = {
        let b = e.banco.lock().unwrap();
        let c = b.cartao(&id).ok().flatten();
        let mut lista = b.cartoes(e.cfg.ia.nota_minima, None, false, None).unwrap_or_default();
        lista.retain(|x| x.id != id);
        // Primeiro os do mesmo tema, como uma fila "a seguir".
        if let Some(c) = &c {
            lista.sort_by_key(|x| (x.tema != c.tema, -x.nota));
        }
        lista.truncate(20);
        (c, lista)
    };
    let Some(c) = cartao else {
        return (StatusCode::NOT_FOUND, "vídeo não encontrado").into_response();
    };
    let aqui = format!("/ver/{}", c.id);
    let gostou = c.opiniao == Some(1);
    let nao_gostou = c.opiniao == Some(0);
    let proximos_html = proximos.iter().map(cartao_lateral).collect::<Vec<_>>().join("\n");

    // youtube-nocookie e rel=0: sem sugestões de outros canais no fim do vídeo.
    let corpo = format!(
        r#"{topo}
<main class="assistir">
  <section class="principal">
    <div class="player"><iframe src="https://www.youtube-nocookie.com/embed/{id}?rel=0&modestbranding=1&autoplay=1" title="{titulo}" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe></div>
    <h1 class="titulo-video">{titulo}</h1>
    <div class="faixa">
      <div class="canal">{avatar}<div><div class="nome-canal">{canal}</div><div class="cinza">{tema}{idioma}</div></div></div>
      <div class="acoes">
        <div class="par">
          <form class="no-lugar" data-acao="gostei" method="post" action="/opiniao"><input type="hidden" name="id" value="{id}"><input type="hidden" name="gostou" value="1"><input type="hidden" name="volta" value="{aqui}"><button class="pilula{g1}" aria-pressed="{g1b}">{ic_gostei}<span>Gostei</span></button></form>
          <form class="no-lugar" data-acao="nao" method="post" action="/opiniao"><input type="hidden" name="id" value="{id}"><input type="hidden" name="gostou" value="0"><input type="hidden" name="volta" value="{aqui}"><button class="pilula{g0}" aria-pressed="{g0b}">{ic_nao}<span>Não gostei</span></button></form>
        </div>
        <form class="no-lugar" data-acao="bloquear" method="post" action="/bloquear"><input type="hidden" name="id" value="{id}"><input type="hidden" name="volta" value="/"><button class="pilula">{ic_bloq}<span>Nunca mais este canal</span></button></form>
        <a class="pilula" href="https://www.youtube.com/watch?v={id}" target="_blank" rel="noopener">{ic_abrir}<span>Abrir no YouTube</span></a>
      </div>
    </div>
    <div class="descricao">
      <p class="linha-meta">{views}{quando} · {dur} · nota {nota} de 10</p>
      <p>{resumo}</p>
      <p class="cinza">Por que entrou: {porque}</p>
    </div>
  </section>
  <aside class="lateral" aria-label="Próximos">
    <h2 class="titulo-lateral">A seguir</h2>
    {proximos_html}
  </aside>
</main>"#,
        topo = topo(None),
        id = esc(&c.id),
        titulo = esc(&c.titulo),
        avatar = avatar(&c, "avatar grande"),
        canal = esc(&c.canal),
        tema = esc(&c.tema),
        idioma = nome_idioma(&c.idioma),
        aqui = esc(&aqui),
        g1 = if gostou { " marcado" } else { "" },
        g1b = gostou,
        g0 = if nao_gostou { " marcado" } else { "" },
        g0b = nao_gostou,
        ic_gostei = ICONE_GOSTEI,
        ic_nao = ICONE_NAO_GOSTEI,
        ic_bloq = ICONE_BLOQUEAR,
        ic_abrir = ICONE_ABRIR,
        views = visualizacoes(c.views),
        quando = c.publicado.as_deref().map(|p| format!(" · {}", ha_quanto(p).replace(' ', "\u{a0}"))).unwrap_or_default(),
        dur = duracao(c.duracao),
        nota = c.nota,
        resumo = esc(&c.resumo),
        porque = esc(&c.porque),
    );
    Html(pagina(&c.titulo, &corpo)).into_response()
}

// ---------- pedaços da página

fn topo(busca: Option<&str>) -> String {
    format!(
        r#"<header class="topo">
  <a class="marca" href="/" aria-label="Garimpo, início"><img src="/marca.svg" alt="" width="28" height="28"><span>Garimpo</span></a>
  <form class="busca" action="/" method="get" role="search">
    <input type="search" name="q" value="{q}" placeholder="Pesquisar nos vídeos garimpados" aria-label="Pesquisar">
    <button aria-label="Pesquisar">{lupa}</button>
  </form>
  <div class="espaco"></div>
</header>"#,
        q = esc(busca.unwrap_or("")),
        lupa = ICONE_LUPA,
    )
}

fn cartao_grade(c: &Cartao, volta: &str) -> String {
    format!(
        r#"<article class="cartao" data-id="{id}" data-tema="{tema}" data-canal="{canal_id}">
  <a class="capa abrir" href="/ver/{id}"><img src="https://i.ytimg.com/vi/{id}/mqdefault.jpg" alt="" loading="lazy"><span class="tempo">{dur}</span></a>
  <div class="info">
    {avatar}
    <div class="textos">
      <h3><a class="abrir" href="/ver/{id}" title="{titulo}">{titulo}</a></h3>
      <p class="cinza">{canal}</p>
      <p class="cinza">{views}{quando}{idioma}</p>
    </div>
    <details class="menu">
      <summary aria-label="Mais opções">{pontos}</summary>
      <div class="menu-lista">
        <form class="rapido" data-acao="nao" method="post" action="/opiniao"><input type="hidden" name="id" value="{id}"><input type="hidden" name="gostou" value="0"><input type="hidden" name="volta" value="{volta}"><button>{ic_nao}Não tenho interesse</button></form>
        <form class="rapido" data-acao="bloquear" method="post" action="/bloquear"><input type="hidden" name="id" value="{id}"><input type="hidden" name="volta" value="{volta}"><button>{ic_bloq}Nunca mais este canal</button></form>
      </div>
    </details>
  </div>
</article>"#,
        id = esc(&c.id),
        dur = duracao_curta(c.duracao),
        avatar = avatar(c, "avatar"),
        titulo = esc(&c.titulo),
        canal = esc(&c.canal),
        canal_id = esc(&c.canal_id),
        tema = esc(&c.tema),
        views = visualizacoes(c.views),
        quando = c.publicado.as_deref().map(|p| format!(" · {}", ha_quanto(p).replace(' ', "\u{a0}"))).unwrap_or_default(),
        idioma = nome_idioma(&c.idioma),
        pontos = ICONE_PONTOS,
        ic_nao = ICONE_NAO_GOSTEI,
        ic_bloq = ICONE_BLOQUEAR,
        volta = esc(volta),
    )
}

fn cartao_lateral(c: &Cartao) -> String {
    format!(
        r#"<a class="lado" href="/ver/{id}">
  <span class="capa-p"><img src="https://i.ytimg.com/vi/{id}/mqdefault.jpg" alt="" loading="lazy"><span class="tempo">{dur}</span></span>
  <span class="lado-textos"><span class="lado-titulo">{titulo}</span><span class="cinza">{canal}</span><span class="cinza">{views}{idioma}</span></span>
</a>"#,
        id = esc(&c.id),
        dur = duracao_curta(c.duracao),
        titulo = esc(&c.titulo),
        canal = esc(&c.canal),
        views = visualizacoes(c.views),
        idioma = nome_idioma(&c.idioma),
    )
}

/// Foto do canal, ou a inicial num círculo colorido se não houver foto.
fn avatar(c: &Cartao, classe: &str) -> String {
    match &c.avatar {
        Some(url) => format!(r#"<img class="{classe}" src="{}" alt="" loading="lazy">"#, esc(url)),
        None => {
            let inicial = c.canal.trim().chars().next().unwrap_or('?').to_uppercase().to_string();
            let tom = c.canal_id.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 360;
            format!(
                r#"<span class="{classe} inicial" style="background:hsl({tom} 45% 38%)" aria-hidden="true">{}</span>"#,
                esc(&inicial)
            )
        }
    }
}

// ---------- ações

#[derive(Deserialize)]
struct Opiniao {
    id: String,
    gostou: u8,
    volta: Option<String>,
}

async fn opiniao(State(e): State<Compartilhado>, h: HeaderMap, Form(o): Form<Opiniao>) -> Response {
    let r = e.banco.lock().unwrap().opinar(&o.id, o.gostou == 1);
    match r {
        Ok(()) if h.contains_key("x-garimpo") => StatusCode::NO_CONTENT.into_response(),
        Ok(()) => Redirect::to(volta_segura(o.volta.as_deref())).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "erro ao guardar").into_response(),
    }
}

#[derive(Deserialize)]
struct Bloqueio {
    id: String,
    volta: Option<String>,
}

async fn bloquear(State(e): State<Compartilhado>, h: HeaderMap, Form(b): Form<Bloqueio>) -> Response {
    let r = {
        let banco = e.banco.lock().unwrap();
        banco.bloquear_canal(&b.id).and_then(|_| banco.opinar(&b.id, false))
    };
    match r {
        Ok(()) if h.contains_key("x-garimpo") => StatusCode::NO_CONTENT.into_response(),
        Ok(()) => Redirect::to(volta_segura(b.volta.as_deref())).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "erro ao guardar").into_response(),
    }
}

/// Só aceita voltar para uma página do próprio Garimpo.
fn volta_segura(v: Option<&str>) -> &str {
    match v {
        Some(v) if v.starts_with('/') && !v.starts_with("//") && !v.contains('\\') => v,
        _ => "/",
    }
}

fn id_valido(id: &str) -> bool {
    id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

// ---------- arquivos fixos

const ESTILO: &str = include_str!("estilo.css");
const APP_JS: &str = include_str!("app.js");

/// Impressão digital do conteúdo: muda o endereço quando o arquivo muda,
/// então o navegador pode guardar o arquivo sem perguntar de novo ao servidor.
fn versao(s: &str) -> u32 {
    s.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

const GUARDAR_UM_ANO: &str = "public, max-age=31536000, immutable";

async fn estilo() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8"), (header::CACHE_CONTROL, GUARDAR_UM_ANO)], ESTILO)
}

async fn app_js() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, GUARDAR_UM_ANO)], APP_JS)
}

async fn marca() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/svg+xml"), (header::CACHE_CONTROL, "public, max-age=86400")], MARCA_SVG)
}

/// A marca: uma pepita facetada.
const MARCA_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path fill="#f2c14e" d="M9 6h14l6 9-13 13L3 15z"/><path fill="#d79a1e" d="M3 15h26L16 28z"/><path fill="#ffe08a" d="M9 6l3 9h8l3-9z"/><path fill="#b97c0f" d="M12 15l4 13 4-13z"/></svg>"##;

fn pagina(titulo: &str, corpo: &str) -> String {
    format!(
        r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<meta name="theme-color" content="#0f0f0f">
<title>{titulo}</title>
<link rel="icon" href="/marca.svg">
<link rel="preconnect" href="https://www.youtube-nocookie.com">
<link rel="preconnect" href="https://i.ytimg.com">
<link rel="stylesheet" href="/estilo.css?v={v_css:x}">
</head>
<body>
{corpo}
<script src="/app.js?v={v_js:x}" defer></script>
</body>
</html>"##,
        titulo = esc(titulo),
        v_css = versao(ESTILO),
        v_js = versao(APP_JS),
    )
}

/// O "cinema": o vídeo abre por cima da lista, sem carregar outra página.
const TEATRO: &str = r#"<div class="teatro" id="teatro" hidden role="dialog" aria-modal="true" aria-labelledby="t-titulo">
  <div class="teatro-caixa">
    <div class="teatro-topo"><button class="fechar" id="t-fechar" aria-label="Fechar">{ic_fechar}</button></div>
    <div class="player"><iframe id="t-player" title="Vídeo" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe></div>
    <h1 class="titulo-video" id="t-titulo"></h1>
    <div class="faixa">
      <div class="canal"><span id="t-avatar"></span><div><div class="nome-canal" id="t-canal"></div><div class="cinza" id="t-tema"></div></div></div>
      <div class="acoes">
        <div class="par">
          <button class="pilula" data-acao="gostei" aria-pressed="false">{ic_gostei}<span>Gostei</span></button>
          <button class="pilula" data-acao="nao" aria-pressed="false">{ic_nao}<span>Não gostei</span></button>
        </div>
        <button class="pilula" data-acao="bloquear">{ic_bloq}<span>Nunca mais este canal</span></button>
        <a class="pilula" id="t-abrir" target="_blank" rel="noopener">{ic_abrir}<span>Abrir no YouTube</span></a>
      </div>
    </div>
    <div class="descricao">
      <p class="linha-meta" id="t-meta"></p>
      <p id="t-resumo"></p>
      <p class="cinza" id="t-porque"></p>
    </div>
  </div>
</div>"#;

// ---------- ícones (traço simples, cor do texto)

const ICONE_LUPA: &str = r#"<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M15.5 15.5L21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>"#;
const ICONE_PONTOS: &str = r#"<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><circle cx="12" cy="5" r="1.8" fill="currentColor"/><circle cx="12" cy="12" r="1.8" fill="currentColor"/><circle cx="12" cy="19" r="1.8" fill="currentColor"/></svg>"#;
const ICONE_GOSTEI: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M7 21H4a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1h3m0 11V10m0 11h10.2a2 2 0 0 0 2-1.7l1.2-7A2 2 0 0 0 18.4 10H14V5.5A2.5 2.5 0 0 0 11.5 3L7 10" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>"#;
const ICONE_NAO_GOSTEI: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M17 3h3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-3m0-11v11m0-11H6.8a2 2 0 0 0-2 1.7l-1.2 7A2 2 0 0 0 5.6 14H10v4.5a2.5 2.5 0 0 0 2.5 2.5L17 14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>"#;
const ICONE_BLOQUEAR: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M6 6l12 12" stroke="currentColor" stroke-width="1.8"/></svg>"#;
const ICONE_FECHAR: &str = r#"<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>"#;
const ICONE_ABRIR: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

// ---------- formatos

/// " · em inglês" para vídeos que não são em português.
fn nome_idioma(codigo: &str) -> String {
    let nome = match codigo {
        "pt" | "?" | "" => return String::new(),
        "en" => "inglês",
        "es" => "espanhol",
        "fr" => "francês",
        "de" => "alemão",
        "it" => "italiano",
        "ja" => "japonês",
        outro => return format!(" · idioma {}", esc(outro)),
    };
    // Espaço que não quebra: "em inglês" nunca fica partido em duas linhas.
    format!(" · em\u{a0}{nome}")
}

fn visualizacoes(n: u64) -> String {
    let numero = |x: f64| {
        let s = if x >= 10.0 { format!("{x:.0}") } else { format!("{x:.1}") };
        s.trim_end_matches(".0").replace('.', ",")
    };
    match n {
        0 => "sem visualizações".into(),
        1 => "1 visualização".into(),
        n if n < 1_000 => format!("{n} visualizações"),
        n if n < 1_000_000 => format!("{} mil visualizações", numero(n as f64 / 1_000.0)),
        n if n < 1_000_000_000 => format!("{} mi de visualizações", numero(n as f64 / 1_000_000.0)),
        n => format!("{} bi de visualizações", numero(n as f64 / 1_000_000_000.0)),
    }
}

/// "há 3 dias", a partir da data AAAAMMDD do YouTube.
fn ha_quanto(aaaammdd: &str) -> String {
    let (Ok(a), Ok(m), Ok(d)) = (
        aaaammdd.get(0..4).unwrap_or("").parse::<i64>(),
        aaaammdd.get(4..6).unwrap_or("").parse::<i64>(),
        aaaammdd.get(6..8).unwrap_or("").parse::<i64>(),
    ) else {
        return String::new();
    };
    let hoje = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|t| t.as_secs() as i64 / 86_400)
        .unwrap_or(0);
    let dias = (hoje - dias_desde_1970(a, m, d)).max(0);
    match dias {
        0 => "hoje".into(),
        1 => "ontem".into(),
        d if d < 7 => format!("há {d} dias"),
        d if d < 14 => "há 1 semana".into(),
        d if d < 30 => format!("há {} semanas", d / 7),
        d if d < 60 => "há 1 mês".into(),
        d if d < 365 => format!("há {} meses", d / 30),
        d if d < 730 => "há 1 ano".into(),
        d => format!("há {} anos", d / 365),
    }
}

/// Dias entre 1/1/1970 e a data (calendário civil).
fn dias_desde_1970(a: i64, m: i64, d: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let ano_da_era = a - era * 400;
    let dia_do_ano = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let dia_da_era = ano_da_era * 365 + ano_da_era / 4 - ano_da_era / 100 + dia_do_ano;
    era * 146_097 + dia_da_era - 719_468
}

fn duracao(s: u64) -> String {
    if s >= 3600 {
        format!("{}h{:02}", s / 3600, (s % 3600) / 60)
    } else {
        format!("{} min", s / 60)
    }
}

/// 12:05 ou 1:02:30, como nas miniaturas.
fn duracao_curta(s: u64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn datas() {
        assert_eq!(dias_desde_1970(1970, 1, 1), 0);
        assert_eq!(dias_desde_1970(2000, 3, 1), 11_017);
        assert_eq!(dias_desde_1970(2026, 12, 20), 20_807);
    }

    #[test]
    fn numeros() {
        assert_eq!(visualizacoes(950), "950 visualizações");
        assert_eq!(visualizacoes(1_500), "1,5 mil visualizações");
        assert_eq!(visualizacoes(256_000), "256 mil visualizações");
        assert_eq!(visualizacoes(1_200_000), "1,2 mi de visualizações");
        assert_eq!(duracao_curta(725), "12:05");
        assert_eq!(duracao_curta(3750), "1:02:30");
    }

    #[test]
    fn volta() {
        assert_eq!(volta_segura(Some("//mal.com")), "/");
        assert_eq!(volta_segura(Some("/\\mal.com")), "/");
        assert_eq!(volta_segura(Some("/ver/abc")), "/ver/abc");
    }
}
