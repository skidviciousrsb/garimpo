//! A tela: grade de vídeos aprovados, página do vídeo com player e próximos,
//! e as opiniões (gostei, não gostei, nunca mais este canal).

use crate::catalogo::{self, ASSUNTOS};
use crate::config::{Config, Tema};
use crate::db::{Banco, Cartao};
use crate::textos::{self, Textos, ha_quanto, nome_idioma, visualizacoes};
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
    /// Configuração do arquivo; as escolhas feitas na tela vêm do banco a cada página.
    cfg: Config,
    caminho_config: std::path::PathBuf,
    banco: Mutex<Banco>,
}

impl Estado {
    fn cfg(&self) -> Config {
        let mut c = self.cfg.clone();
        let _ = self.banco.lock().unwrap().aplicar_ajustes(&mut c);
        c
    }
}

type Compartilhado = Arc<Estado>;

pub async fn servir(cfg: Config, banco: Banco, caminho_config: std::path::PathBuf) -> anyhow::Result<()> {
    let endereco = cfg.web.endereco.clone();
    let estado = Arc::new(Estado { cfg, caminho_config, banco: Mutex::new(banco) });
    let app = Router::new()
        .route("/", get(inicio))
        .route("/ajustes", get(ajustes).post(salvar_ajustes))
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
    let cfg = e.cfg();
    if cfg.temas.is_empty() {
        // Primeira vez: antes de tudo, a pessoa escolhe os assuntos.
        return Redirect::to("/ajustes").into_response();
    }
    let l = cfg.geral.lingua.as_str();
    let t = textos::de(l);
    let tema = f.tema.filter(|t| !t.is_empty());
    let busca = f.q.map(|q| q.trim().to_string()).filter(|q| !q.is_empty());
    let (cartoes, gasto, (_, _, julgados, esperando)) = {
        let b = e.banco.lock().unwrap();
        match (
            b.cartoes(cfg.ia.nota_minima, tema.as_deref(), false, busca.as_deref()),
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
    chips.push_str(&chip(t.tudo, "", tema.is_none()));
    for x in &cfg.temas {
        chips.push_str(&chip(&x.nome, &x.nome, tema.as_deref() == Some(x.nome.as_str())));
    }

    let volta = match (&tema, &busca) {
        (Some(t), _) => format!("/?tema={}", urlencoding::encode(t)),
        (None, Some(q)) => format!("/?q={}", urlencoding::encode(q)),
        _ => "/".to_string(),
    };
    let procurando = crate::rodada_em_andamento(&cfg);
    let grade = if cartoes.is_empty() {
        let texto = if busca.is_some() {
            t.nada_busca
        } else if procurando {
            t.procurando
        } else {
            t.nada_novo
        };
        format!(r#"<p class="vazio">{texto}</p>"#)
    } else {
        cartoes.iter().map(|c| cartao_grade(c, &volta, l)).collect::<Vec<_>>().join("\n")
    };
    let faixa = if procurando && !cartoes.is_empty() {
        format!(r#"<p class="faixa-aviso" role="status">{}</p>"#, t.procurando)
    } else {
        String::new()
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
                    "idioma": nome_idioma(&c.idioma, l).trim_start_matches(" · "),
                    "meta": format!(
                        "{}{} · {} · {}",
                        visualizacoes(c.views, l),
                        c.publicado.as_deref().map(|p| format!(" · {}", quando(p, l))).unwrap_or_default(),
                        duracao(c.duracao),
                        t.nota.replace("{nota}", &c.nota.to_string())
                    ),
                    "resumo": c.resumo,
                    "porque": c.porque,
                }),
            )
        })
        .collect();
    let json = serde_json::to_string(&dados).unwrap_or_else(|_| "{}".into()).replace("</", "<\\/");

    // Frases que o app.js mostra, na língua da tela.
    let frases = serde_json::json!({
        "sem_conexao": t.sem_conexao,
        "canal_bloqueado": t.canal_bloqueado,
        "por_que": t.por_que,
    })
    .to_string()
    .replace("</", "<\\/");
    let rodape = t
        .rodape
        .replace("{julgados}", &julgados.to_string())
        .replace("{fila}", &esperando.to_string())
        .replace("{gasto}", &format!("{gasto:.2}"))
        .replace("{teto}", &format!("{:.2}", cfg.ia.teto_mensal_usd));

    let corpo = format!(
        r#"{topo}
<nav class="chips" aria-label="{rotulo_temas}">{chips}</nav>
{faixa}
<main class="grade">{grade}</main>
<p class="vazio" id="nada" hidden>{nada}</p>
<footer class="rodape">{rodape}</footer>
{teatro}
<script type="application/json" id="dados">{json}</script>
<script type="application/json" id="frases">{frases}</script>"#,
        topo = topo(busca.as_deref(), t),
        rotulo_temas = t.temas,
        nada = t.nada,
        teatro = teatro(t),
    );
    Html(pagina("Garimpo", &corpo, t)).into_response()
}

async fn ver(State(e): State<Compartilhado>, Path(id): Path<String>) -> Response {
    if !id_valido(&id) {
        return (StatusCode::NOT_FOUND, "vídeo inválido").into_response();
    }
    let cfg = e.cfg();
    let l = cfg.geral.lingua.as_str();
    let t = textos::de(l);
    let (cartao, proximos) = {
        let b = e.banco.lock().unwrap();
        let c = b.cartao(&id).ok().flatten();
        let mut lista = b.cartoes(cfg.ia.nota_minima, None, false, None).unwrap_or_default();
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
    let proximos_html = proximos.iter().map(|x| cartao_lateral(x, l)).collect::<Vec<_>>().join("\n");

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
          <form class="no-lugar" data-acao="gostei" method="post" action="/opiniao"><input type="hidden" name="id" value="{id}"><input type="hidden" name="gostou" value="1"><input type="hidden" name="volta" value="{aqui}"><button class="pilula{g1}" aria-pressed="{g1b}">{ic_gostei}<span>{tx_gostei}</span></button></form>
          <form class="no-lugar" data-acao="nao" method="post" action="/opiniao"><input type="hidden" name="id" value="{id}"><input type="hidden" name="gostou" value="0"><input type="hidden" name="volta" value="{aqui}"><button class="pilula{g0}" aria-pressed="{g0b}">{ic_nao}<span>{tx_nao}</span></button></form>
        </div>
        <form class="no-lugar" data-acao="bloquear" method="post" action="/bloquear"><input type="hidden" name="id" value="{id}"><input type="hidden" name="volta" value="/"><button class="pilula">{ic_bloq}<span>{tx_bloq}</span></button></form>
        <a class="pilula" href="https://www.youtube.com/watch?v={id}" target="_blank" rel="noopener">{ic_abrir}<span>{tx_abrir}</span></a>
      </div>
    </div>
    <div class="descricao">
      <p class="linha-meta">{views}{quando} · {dur} · {nota}</p>
      <p>{resumo}</p>
      <p class="cinza">{tx_porque} {porque}</p>
    </div>
  </section>
  <aside class="lateral" aria-label="{tx_proximos}">
    <h2 class="titulo-lateral">{tx_seguir}</h2>
    {proximos_html}
  </aside>
</main>"#,
        topo = topo(None, t),
        tx_gostei = t.gostei,
        tx_nao = t.nao_gostei,
        tx_bloq = t.nunca_mais,
        tx_abrir = t.abrir_youtube,
        tx_porque = t.por_que,
        tx_proximos = t.proximos,
        tx_seguir = t.a_seguir,
        id = esc(&c.id),
        titulo = esc(&c.titulo),
        avatar = avatar(&c, "avatar grande"),
        canal = esc(&c.canal),
        tema = esc(&c.tema),
        idioma = nome_idioma(&c.idioma, l),
        aqui = esc(&aqui),
        g1 = if gostou { " marcado" } else { "" },
        g1b = gostou,
        g0 = if nao_gostou { " marcado" } else { "" },
        g0b = nao_gostou,
        ic_gostei = ICONE_GOSTEI,
        ic_nao = ICONE_NAO_GOSTEI,
        ic_bloq = ICONE_BLOQUEAR,
        ic_abrir = ICONE_ABRIR,
        views = visualizacoes(c.views, l),
        quando = c.publicado.as_deref().map(|p| format!(" · {}", quando(p, l).replace(' ', "\u{a0}"))).unwrap_or_default(),
        dur = duracao(c.duracao),
        nota = t.nota.replace("{nota}", &c.nota.to_string()),
        resumo = esc(&c.resumo),
        porque = esc(&c.porque),
    );
    Html(pagina(&c.titulo, &corpo, t)).into_response()
}

// ---------- pedaços da página

fn topo(busca: Option<&str>, t: &Textos) -> String {
    format!(
        r#"<header class="topo">
  <a class="marca" href="/" aria-label="{inicio}"><img src="/marca.svg" alt="" width="28" height="28"><span>Garimpo</span></a>
  <form class="busca" action="/" method="get" role="search">
    <input type="search" name="q" value="{q}" placeholder="{dica}" aria-label="{pesquisar}">
    <button aria-label="{pesquisar}">{lupa}</button>
  </form>
  <div class="espaco"><a class="engrenagem" href="/ajustes" aria-label="{ajustes}" title="{ajustes}">{ic_ajustes}</a></div>
</header>"#,
        inicio = t.inicio,
        dica = t.pesquisar_dica,
        pesquisar = t.pesquisar,
        ajustes = t.ajustes,
        ic_ajustes = ICONE_AJUSTES,
        q = esc(busca.unwrap_or("")),
        lupa = ICONE_LUPA,
    )
}

fn cartao_grade(c: &Cartao, volta: &str, l: &str) -> String {
    let t = textos::de(l);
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
      <summary aria-label="{tx_mais}">{pontos}</summary>
      <div class="menu-lista">
        <form class="rapido" data-acao="nao" method="post" action="/opiniao"><input type="hidden" name="id" value="{id}"><input type="hidden" name="gostou" value="0"><input type="hidden" name="volta" value="{volta}"><button>{ic_nao}{tx_sem}</button></form>
        <form class="rapido" data-acao="bloquear" method="post" action="/bloquear"><input type="hidden" name="id" value="{id}"><input type="hidden" name="volta" value="{volta}"><button>{ic_bloq}{tx_bloq}</button></form>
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
        views = visualizacoes(c.views, l),
        quando = c.publicado.as_deref().map(|p| format!(" · {}", quando(p, l).replace(' ', "\u{a0}"))).unwrap_or_default(),
        idioma = nome_idioma(&c.idioma, l),
        tx_mais = t.mais_opcoes,
        tx_sem = t.sem_interesse,
        tx_bloq = t.nunca_mais,
        pontos = ICONE_PONTOS,
        ic_nao = ICONE_NAO_GOSTEI,
        ic_bloq = ICONE_BLOQUEAR,
        volta = esc(volta),
    )
}

fn cartao_lateral(c: &Cartao, l: &str) -> String {
    format!(
        r#"<a class="lado" href="/ver/{id}">
  <span class="capa-p"><img src="https://i.ytimg.com/vi/{id}/mqdefault.jpg" alt="" loading="lazy"><span class="tempo">{dur}</span></span>
  <span class="lado-textos"><span class="lado-titulo">{titulo}</span><span class="cinza">{canal}</span><span class="cinza">{views}{idioma}</span></span>
</a>"#,
        id = esc(&c.id),
        dur = duracao_curta(c.duracao),
        titulo = esc(&c.titulo),
        canal = esc(&c.canal),
        views = visualizacoes(c.views, l),
        idioma = nome_idioma(&c.idioma, l),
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
    if !mesma_origem(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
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
    if !mesma_origem(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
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

// ---------- primeira tela e ajustes: assuntos, idiomas, língua da tela

#[derive(Deserialize)]
struct PedidoAjustes {
    lingua: Option<String>,
    erro: Option<String>,
}

async fn ajustes(State(e): State<Compartilhado>, h: HeaderMap, Query(p): Query<PedidoAjustes>) -> Response {
    let cfg = e.cfg();
    let primeira_vez = cfg.temas.is_empty();
    let salva = e.banco.lock().unwrap().ajuste("lingua").ok().flatten();
    // Língua desta página: a que a pessoa tocou, a já escolhida, ou (na primeira vez) a do navegador.
    let l = match p.lingua.as_deref() {
        Some("en") => "en",
        Some("pt") => "pt",
        _ if salva.is_none() && primeira_vez => lingua_do_navegador(&h).unwrap_or(&cfg.geral.lingua),
        _ => cfg.geral.lingua.as_str(),
    };
    let l = if l == "en" { "en" } else { "pt" };
    let t = textos::de(l);

    let escolhidos: Vec<&str> = cfg.temas.iter().filter_map(|x| catalogo::pelo_nome(&x.nome)).map(|a| a.id).collect();
    let marcado = |sim: bool| if sim { " checked" } else { "" };
    let mut lista = String::new();
    for a in ASSUNTOS {
        lista.push_str(&format!(
            r#"<label class="opcao"><input type="checkbox" name="assunto" value="{id}"{m}><span>{nome}</span></label>"#,
            id = a.id,
            m = marcado(escolhidos.contains(&a.id)),
            nome = esc(a.nome(l)),
        ));
    }
    // Assuntos que a pessoa escreveu (não estão na lista pronta).
    for x in cfg.temas.iter().filter(|x| catalogo::pelo_nome(&x.nome).is_none()) {
        lista.push_str(&format!(
            r#"<label class="opcao"><input type="checkbox" name="proprio" value="{n}" checked><span>{n}</span></label>"#,
            n = esc(&x.nome),
        ));
    }
    let idiomas = if cfg.filtro.idiomas.is_empty() { vec!["pt".to_string(), "en".to_string()] } else { cfg.filtro.idiomas.clone() };
    let idioma = |codigo: &str, nome: &str| {
        format!(
            r#"<label class="opcao"><input type="checkbox" name="idioma" value="{codigo}"{m}><span>{nome}</span></label>"#,
            m = marcado(idiomas.iter().any(|i| i == codigo)),
        )
    };
    let lingua_link = |codigo: &str, nome: &str| {
        format!(
            r#"<a class="chip{a}" href="/ajustes?lingua={codigo}"{c}>{nome}</a>"#,
            a = if l == codigo { " ativo" } else { "" },
            c = if l == codigo { r#" aria-current="true""# } else { "" },
        )
    };
    let erro = match p.erro.as_deref() {
        Some("assunto") => format!(r#"<p class="erro" role="alert">{}</p>"#, t.falta_assunto),
        Some("idioma") => format!(r#"<p class="erro" role="alert">{}</p>"#, t.falta_idioma),
        _ => String::new(),
    };
    let (titulo, intro, botao) = if primeira_vez {
        (t.boas_vindas, format!(r#"<p class="intro">{}</p><p class="cinza">{}</p>"#, t.boas_vindas_texto, t.sem_login), t.comecar)
    } else {
        (t.ajustes, String::new(), t.salvar)
    };

    let corpo = format!(
        r#"{topo}
<main class="ajustes">
<h1>{titulo}</h1>
{intro}
{erro}
<form method="post" action="/ajustes">
  <input type="hidden" name="lingua" value="{l}">
  <section>
    <h2>{tx_lingua}</h2>
    <div class="opcoes">{pt}{en}</div>
  </section>
  <section>
    <h2>{tx_assuntos}</h2>
    <p class="cinza">{tx_assuntos_dica}</p>
    <div class="opcoes">{lista}</div>
    <details class="outro">
      <summary>{tx_outro}</summary>
      <label class="campo"><span>{tx_outro_nome}</span><input name="outro_nome" maxlength="40"></label>
      <label class="campo"><span>{tx_outro_palavras}</span><input name="outro_palavras" maxlength="300"></label>
      <p class="cinza">{tx_outro_dica}</p>
    </details>
  </section>
  <section>
    <h2>{tx_idiomas}</h2>
    <p class="cinza">{tx_idiomas_dica}</p>
    <div class="opcoes">{i_pt}{i_en}</div>
  </section>
  <section>
    <h2>{tx_gosto}</h2>
    <p class="cinza">{tx_gosto_dica}</p>
    <textarea name="gosto" rows="3" maxlength="1000">{gosto}</textarea>
  </section>
  <button class="botao" type="submit">{botao}</button>
</form>
</main>"#,
        topo = if primeira_vez { topo_simples(t) } else { topo(None, t) },
        tx_lingua = t.lingua_tela,
        pt = lingua_link("pt", "Português"),
        en = lingua_link("en", "English"),
        tx_assuntos = t.assuntos,
        tx_assuntos_dica = t.assuntos_dica,
        tx_outro = t.outro_assunto,
        tx_outro_nome = t.outro_nome,
        tx_outro_palavras = t.outro_palavras,
        tx_outro_dica = t.outro_dica,
        tx_idiomas = t.idiomas_videos,
        tx_idiomas_dica = t.idiomas_dica,
        i_pt = idioma("pt", if l == "en" { "Portuguese" } else { "Português" }),
        i_en = idioma("en", if l == "en" { "English" } else { "Inglês" }),
        tx_gosto = t.gosto,
        tx_gosto_dica = t.gosto_dica,
        gosto = esc(cfg.ia.gosto.trim()),
    );
    Html(pagina(titulo, &corpo, t)).into_response()
}

async fn salvar_ajustes(State(e): State<Compartilhado>, h: HeaderMap, corpo: String) -> Response {
    if !mesma_origem(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let campos = ler_formulario(&corpo);
    let valores = |nome: &str| campos.iter().filter(|(k, _)| k == nome).map(|(_, v)| v.trim().to_string()).collect::<Vec<_>>();
    let um = |nome: &str| valores(nome).into_iter().next().unwrap_or_default();

    let antes = e.cfg();
    let lingua = if um("lingua") == "en" { "en" } else { "pt" };
    let idiomas: Vec<String> = valores("idioma").into_iter().filter(|i| i == "pt" || i == "en").collect();
    let mut temas: Vec<Tema> = Vec::new();
    for id in valores("assunto") {
        if let Some(a) = ASSUNTOS.iter().find(|a| a.id == id) {
            let mut buscas = std::collections::BTreeMap::new();
            buscas.insert("pt".to_string(), a.buscas_pt.iter().map(|x| x.to_string()).collect());
            buscas.insert("en".to_string(), a.buscas_en.iter().map(|x| x.to_string()).collect());
            temas.push(Tema { nome: a.nome(lingua).to_string(), buscas });
        }
    }
    let proprios = valores("proprio");
    for x in antes.temas.iter().filter(|x| catalogo::pelo_nome(&x.nome).is_none() && proprios.contains(&x.nome)) {
        temas.push(x.clone());
    }
    let nome = um("outro_nome");
    let palavras: Vec<String> = um("outro_palavras").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).take(6).collect();
    if !nome.is_empty() && !palavras.is_empty() && !temas.iter().any(|x| x.nome.to_lowercase() == nome.to_lowercase()) {
        let mut buscas = std::collections::BTreeMap::new();
        buscas.insert("*".to_string(), palavras);
        temas.push(Tema { nome: nome.chars().take(40).collect(), buscas });
    }
    if temas.is_empty() {
        return Redirect::to(&format!("/ajustes?lingua={lingua}&erro=assunto")).into_response();
    }
    if idiomas.is_empty() {
        return Redirect::to(&format!("/ajustes?lingua={lingua}&erro=idioma")).into_response();
    }

    let r = (|| -> anyhow::Result<()> {
        let b = e.banco.lock().unwrap();
        if lingua != antes.geral.lingua {
            // Os vídeos já avaliados passam a mostrar o tema com o nome na língua nova.
            for a in ASSUNTOS {
                b.renomear_tema(a.nome(&antes.geral.lingua), a.nome(lingua))?;
            }
        }
        b.definir_ajuste("lingua", lingua)?;
        b.definir_ajuste("idiomas", &idiomas.join(","))?;
        b.definir_ajuste("gosto", um("gosto").chars().take(1000).collect::<String>().as_str())?;
        b.definir_ajuste("temas", &serde_json::to_string(&temas)?)?;
        Ok(())
    })();
    if r.is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "erro ao guardar").into_response();
    }
    // Assunto ou idioma novo: já começa a procurar, sem esperar a próxima rodada.
    let novos = temas.iter().any(|x| !antes.temas.contains(x)) || idiomas.iter().any(|i| !antes.filtro.idiomas.contains(i));
    if novos {
        crate::comecar_rodada(&e.caminho_config);
    }
    Redirect::to("/").into_response()
}

/// Lê o corpo de um formulário (aceita o mesmo nome várias vezes, como nas caixas de marcar).
fn ler_formulario(corpo: &str) -> Vec<(String, String)> {
    let dec = |x: &str| urlencoding::decode(&x.replace('+', " ")).map(|c| c.into_owned()).unwrap_or_default();
    corpo
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (dec(k), dec(v))
        })
        .collect()
}

fn lingua_do_navegador(h: &HeaderMap) -> Option<&'static str> {
    let pedido = h.get(header::ACCEPT_LANGUAGE)?.to_str().ok()?.to_lowercase();
    Some(if pedido.trim_start().starts_with("pt") { "pt" } else { "en" })
}

/// Recusa pedidos vindos de outro site (um link malicioso não consegue mudar nada aqui).
fn mesma_origem(h: &HeaderMap) -> bool {
    let Some(origem) = h.get(header::ORIGIN) else { return true };
    let host = h.get(header::HOST).and_then(|x| x.to_str().ok()).unwrap_or("");
    origem.to_str().ok().and_then(|o| o.split("://").nth(1)) == Some(host)
}

fn topo_simples(t: &Textos) -> String {
    format!(
        r#"<header class="topo"><span class="marca" aria-label="{inicio}"><img src="/marca.svg" alt="" width="28" height="28"><span>Garimpo</span></span></header>"#,
        inicio = t.inicio
    )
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

fn pagina(titulo: &str, corpo: &str, t: &Textos) -> String {
    format!(
        r##"<!DOCTYPE html>
<html lang="{lang}">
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
        lang = t.html_lang,
        titulo = esc(titulo),
        v_css = versao(ESTILO),
        v_js = versao(APP_JS),
    )
}

/// O "cinema": o vídeo abre por cima da lista, sem carregar outra página.
fn teatro(t: &Textos) -> String {
    TEATRO
        .replace("{ic_gostei}", ICONE_GOSTEI)
        .replace("{ic_nao}", ICONE_NAO_GOSTEI)
        .replace("{ic_bloq}", ICONE_BLOQUEAR)
        .replace("{ic_abrir}", ICONE_ABRIR)
        .replace("{ic_fechar}", ICONE_FECHAR)
        .replace("{tx_fechar}", t.fechar)
        .replace("{tx_video}", t.video)
        .replace("{tx_gostei}", t.gostei)
        .replace("{tx_nao}", t.nao_gostei)
        .replace("{tx_bloq}", t.nunca_mais)
        .replace("{tx_abrir}", t.abrir_youtube)
}

const TEATRO: &str = r#"<div class="teatro" id="teatro" hidden role="dialog" aria-modal="true" aria-labelledby="t-titulo">
  <div class="teatro-caixa">
    <div class="teatro-topo"><button class="fechar" id="t-fechar" aria-label="{tx_fechar}">{ic_fechar}</button></div>
    <div class="player"><iframe id="t-player" title="{tx_video}" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe></div>
    <h1 class="titulo-video" id="t-titulo"></h1>
    <div class="faixa">
      <div class="canal"><span id="t-avatar"></span><div><div class="nome-canal" id="t-canal"></div><div class="cinza" id="t-tema"></div></div></div>
      <div class="acoes">
        <div class="par">
          <button class="pilula" data-acao="gostei" aria-pressed="false">{ic_gostei}<span>{tx_gostei}</span></button>
          <button class="pilula" data-acao="nao" aria-pressed="false">{ic_nao}<span>{tx_nao}</span></button>
        </div>
        <button class="pilula" data-acao="bloquear">{ic_bloq}<span>{tx_bloq}</span></button>
        <a class="pilula" id="t-abrir" target="_blank" rel="noopener">{ic_abrir}<span>{tx_abrir}</span></a>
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

const ICONE_AJUSTES: &str = r#"<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>"#;
const ICONE_LUPA: &str = r#"<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M15.5 15.5L21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>"#;
const ICONE_PONTOS: &str = r#"<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><circle cx="12" cy="5" r="1.8" fill="currentColor"/><circle cx="12" cy="12" r="1.8" fill="currentColor"/><circle cx="12" cy="19" r="1.8" fill="currentColor"/></svg>"#;
const ICONE_GOSTEI: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M7 21H4a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1h3m0 11V10m0 11h10.2a2 2 0 0 0 2-1.7l1.2-7A2 2 0 0 0 18.4 10H14V5.5A2.5 2.5 0 0 0 11.5 3L7 10" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>"#;
const ICONE_NAO_GOSTEI: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M17 3h3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-3m0-11v11m0-11H6.8a2 2 0 0 0-2 1.7l-1.2 7A2 2 0 0 0 5.6 14H10v4.5a2.5 2.5 0 0 0 2.5 2.5L17 14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>"#;
const ICONE_BLOQUEAR: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M6 6l12 12" stroke="currentColor" stroke-width="1.8"/></svg>"#;
const ICONE_FECHAR: &str = r#"<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>"#;
const ICONE_ABRIR: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

// ---------- formatos

/// "há 3 dias" ou "3 days ago", a partir da data AAAAMMDD do YouTube.
fn quando(aaaammdd: &str, lingua: &str) -> String {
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
    ha_quanto((hoje - dias_desde_1970(a, m, d)).max(0), lingua)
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

pub fn esc(s: &str) -> String {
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
        assert_eq!(visualizacoes(950, "pt"), "950 visualizações");
        assert_eq!(visualizacoes(1_500, "pt"), "1,5 mil visualizações");
        assert_eq!(visualizacoes(256_000, "pt"), "256 mil visualizações");
        assert_eq!(visualizacoes(1_200_000, "pt"), "1,2 mi de visualizações");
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
