//! O juiz: uma IA lê título, descrição e legenda e dá a nota do vídeo.

use crate::config::Config;
use crate::db::Exemplo;
use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct Veredito {
    /// Nota de 0 a 10. Só 7 ou mais aparece para a pessoa.
    pub nota: u8,
    /// Um dos temas da lista, ou "Outro".
    pub tema: String,
    /// Uma ou duas frases simples, em português do Brasil, dizendo o que a pessoa vai ver. Sem citar o idioma.
    pub resumo: String,
    /// Motivo da nota, em até 15 palavras, em português do Brasil.
    pub porque: String,
    pub caca_clique: bool,
    pub desgraca: bool,
    pub conselho_vazio: bool,
    pub propaganda: bool,
}

pub struct Entrada<'a> {
    pub titulo: &'a str,
    pub canal: &'a str,
    pub duracao: u64,
    pub views: u64,
    pub publicado: Option<&'a str>,
    pub idioma: Option<&'a str>,
    pub descricao: &'a str,
    pub legenda: Option<&'a str>,
    /// Vídeos recentes do canal e mediana de visualizações deles.
    pub perfil_canal: Option<(u64, u64)>,
}

pub struct Resultado {
    pub veredito: Veredito,
    pub custo: f64,
}

/// IAs que falam o protocolo de chat da OpenAI: nome, endereço padrão e variável da chave.
/// Quase todas as IAs do mercado, ocidentais e chinesas, aceitam esse protocolo.
pub const PROVEDORES: &[(&str, &str, &str)] = &[
    ("openai", "https://api.openai.com/v1", "OPENAI_API_KEY"),
    ("deepseek", "https://api.deepseek.com/v1", "DEEPSEEK_API_KEY"),
    ("gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "GEMINI_API_KEY"),
    ("qwen", "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "DASHSCOPE_API_KEY"),
    ("kimi", "https://api.moonshot.ai/v1", "MOONSHOT_API_KEY"),
    ("glm", "https://api.z.ai/api/paas/v4", "ZAI_API_KEY"),
    ("mistral", "https://api.mistral.ai/v1", "MISTRAL_API_KEY"),
    ("groq", "https://api.groq.com/openai/v1", "GROQ_API_KEY"),
    ("openrouter", "https://openrouter.ai/api/v1", "OPENROUTER_API_KEY"),
    ("grok", "https://api.x.ai/v1", "XAI_API_KEY"),
    ("together", "https://api.together.xyz/v1", "TOGETHER_API_KEY"),
    ("perplexity", "https://api.perplexity.ai", "PERPLEXITY_API_KEY"),
    ("ollama", "http://localhost:11434/v1", ""),
    ("lmstudio", "http://localhost:1234/v1", ""),
    ("compativel", "", "IA_API_KEY"),
];

/// Outros nomes que as pessoas usam para a mesma IA.
fn nome_oficial(provedor: &str) -> String {
    let p = provedor.trim().to_lowercase();
    match p.as_str() {
        "claude" => "anthropic",
        "chatgpt" | "gpt" => "openai",
        "google" => "gemini",
        "alibaba" | "dashscope" | "tongyi" => "qwen",
        "moonshot" => "kimi",
        "zhipu" | "zai" | "z.ai" | "chatglm" | "bigmodel" => "glm",
        "xai" | "x.ai" => "grok",
        "local" | "llama.cpp" | "vllm" => "compativel",
        _ => p.as_str(),
    }
    .to_string()
}

/// Conexão com uma IA do protocolo de chat da OpenAI.
struct Compativel {
    url: String,
    chave: Option<String>,
    /// Algumas IAs recusam o pedido de "responda em JSON"; aí o pedido vai sem ele.
    sem_formato: std::sync::atomic::AtomicBool,
}

pub struct Juiz {
    cfg: Config,
    anthropic: Option<anthropic::Client>,
    compativel: Option<Compativel>,
    http: reqwest::Client,
    instrucoes: String,
}

impl Juiz {
    pub fn novo(cfg: &Config) -> Result<Self> {
        let provedor = nome_oficial(&cfg.ia.provedor);
        let mut anthropic = None;
        let mut compativel = None;
        if provedor == "anthropic" {
            anthropic = Some(anthropic::Client::from_env().context(
                "falta a chave da Anthropic: coloque ANTHROPIC_API_KEY no arquivo de chave (veja o README)",
            )?);
        } else {
            let Some(&(_, url_padrao, env_padrao)) = PROVEDORES.iter().find(|(n, _, _)| *n == provedor) else {
                let nomes: Vec<&str> = PROVEDORES.iter().map(|(n, _, _)| *n).collect();
                bail!("provedor desconhecido / unknown provider: \"{}\". Use \"anthropic\" ou um destes: {}", cfg.ia.provedor, nomes.join(", "));
            };
            let url = cfg.ia.url.clone().unwrap_or_else(|| url_padrao.to_string());
            if url.is_empty() {
                bail!("provedor \"compativel\" precisa de url, por exemplo url = \"http://localhost:8000/v1\"");
            }
            let env = cfg.ia.chave_env.clone().unwrap_or_else(|| env_padrao.to_string());
            let chave = [env.as_str(), "IA_API_KEY"]
                .iter()
                .filter(|e| !e.is_empty())
                .find_map(|e| std::env::var(e).ok().filter(|v| !v.trim().is_empty()));
            // IA na própria máquina ou na rede de casa pode não pedir chave.
            let local = matches!(provedor.as_str(), "ollama" | "lmstudio" | "compativel");
            if chave.is_none() && !local {
                bail!("falta a chave da IA / missing API key: coloque {env}=... no arquivo de chave (veja o README)");
            }
            if cfg.ia.preco_entrada == 0.0 && cfg.ia.preco_saida == 0.0 && !local {
                eprintln!("aviso: preco_entrada e preco_saida estão em 0, então o teto do mês não consegue segurar o gasto");
            }
            compativel = Some(Compativel { url, chave, sem_formato: false.into() });
        }
        Ok(Self {
            instrucoes: instrucoes(cfg),
            cfg: cfg.clone(),
            anthropic,
            compativel,
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(180))
                .build()
                .expect("cliente http"),
        })
    }

    pub async fn julgar(&self, e: &Entrada<'_>, gostei: &[Exemplo], nao_gostei: &[Exemplo]) -> Result<Resultado> {
        let pedido = montar_pedido(e, gostei, nao_gostei);
        if self.anthropic.is_some() {
            self.julgar_anthropic(pedido).await
        } else {
            self.julgar_compativel(pedido).await
        }
    }

    async fn julgar_anthropic(&self, pedido: String) -> Result<Resultado> {
        use anthropic::types::messages::{
            EffortLevel, JsonOutputFormat, MessageCreateParams, MessageParam, OutputConfig,
        };
        let client = self.anthropic.as_ref().expect("cliente anthropic");
        let params = MessageCreateParams::new(self.cfg.ia.modelo.as_str(), [MessageParam::user(pedido)], 4000)
            .system(self.instrucoes.as_str())
            .output_config(
                OutputConfig::new()
                    .format(JsonOutputFormat::for_type::<Veredito>())
                    .effort(EffortLevel::Low),
            );
        let msg = client.messages().create(&params).await?;
        let custo = (msg.usage.input_tokens as f64 * self.cfg.ia.preco_entrada
            + msg.usage.output_tokens as f64 * self.cfg.ia.preco_saida)
            / 1_000_000.0;
        let veredito = msg
            .parse_output::<Veredito>()
            .map_err(|e| anyhow::anyhow!("resposta sem nota (parada: {:?}): {e}", msg.stop_reason))?;
        Ok(Resultado { veredito, custo })
    }

    async fn julgar_compativel(&self, pedido: String) -> Result<Resultado> {
        use std::sync::atomic::Ordering;
        let c = self.compativel.as_ref().expect("conexão compatível");
        let endereco = format!("{}/chat/completions", c.url.trim_end_matches('/'));
        let mensagens = serde_json::json!([
            {"role": "system", "content": format!("{}\n\n{}", self.instrucoes, FORMATO_JSON)},
            {"role": "user", "content": pedido},
        ]);
        let mut tentativa = 0;
        let mut com_formato = !c.sem_formato.load(Ordering::Relaxed);
        let r: serde_json::Value = loop {
            tentativa += 1;
            let mut corpo = serde_json::json!({ "model": self.cfg.ia.modelo, "messages": mensagens });
            if com_formato {
                corpo["response_format"] = serde_json::json!({ "type": "json_object" });
            }
            let mut req = self.http.post(&endereco).json(&corpo);
            if let Some(chave) = &c.chave {
                req = req.bearer_auth(chave);
            }
            let resp = match req.send().await {
                Ok(r) => r,
                Err(e) if tentativa < 3 => {
                    eprintln!("IA sem resposta ({e}); tento de novo");
                    tokio::time::sleep(std::time::Duration::from_secs(5 * tentativa)).await;
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            let status = resp.status();
            if status.is_success() {
                if !com_formato {
                    // Deu certo sem o "responda em JSON": nas próximas, já vai sem.
                    c.sem_formato.store(true, Ordering::Relaxed);
                }
                break resp.json().await?;
            }
            let texto = resp.text().await.unwrap_or_default();
            // Pedido recusado: talvez a IA não aceite o "responda em JSON". Tenta sem.
            if (status.as_u16() == 400 || status.as_u16() == 422) && com_formato {
                com_formato = false;
                continue;
            }
            // Fila cheia ou instabilidade: espera e tenta de novo.
            if (status.as_u16() == 429 || status.is_server_error()) && tentativa < 3 {
                tokio::time::sleep(std::time::Duration::from_secs(10 * tentativa)).await;
                continue;
            }
            bail!("a IA recusou o pedido ({status}): {}", texto.chars().take(300).collect::<String>());
        };
        let texto = texto_da_resposta(&r["choices"][0]["message"]["content"]).context("resposta vazia")?;
        let veredito = ler_veredito(&texto)?;
        let custo = (r["usage"]["prompt_tokens"].as_f64().unwrap_or(0.0) * self.cfg.ia.preco_entrada
            + r["usage"]["completion_tokens"].as_f64().unwrap_or(0.0) * self.cfg.ia.preco_saida)
            / 1_000_000.0;
        Ok(Resultado { veredito, custo })
    }
}

/// O conteúdo vem como texto ou como lista de pedaços, conforme a IA.
fn texto_da_resposta(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(partes) => Some(
            partes
                .iter()
                .filter_map(|p| p["text"].as_str().or(p.as_str()))
                .collect::<Vec<_>>()
                .join(""),
        ),
        _ => None,
    }
}

/// Lê a nota com tolerância: cada IA responde de um jeito (cercas de código,
/// raciocínio entre <think>, número como texto, sim/não no lugar de true/false).
pub fn ler_veredito(texto: &str) -> Result<Veredito> {
    let mut t = texto.to_string();
    while let (Some(i), Some(j)) = (t.find("<think>"), t.find("</think>")) {
        if j < i {
            break;
        }
        t.replace_range(i..j + "</think>".len(), "");
    }
    let (Some(ini), Some(fim)) = (t.find('{'), t.rfind('}')) else {
        bail!("a IA não devolveu a nota no formato pedido: {}", texto.chars().take(200).collect::<String>());
    };
    let v: serde_json::Value = serde_json::from_str(&t[ini..=fim])
        .with_context(|| format!("a IA devolveu um JSON quebrado: {}", texto.chars().take(200).collect::<String>()))?;
    let nota = match &v["nota"] {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().replace(',', ".").split('/').next().and_then(|x| x.trim().parse().ok()),
        _ => None,
    }
    .context("a IA não deu a nota")?;
    let texto_de = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let sim = |k: &str| match &v[k] {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        serde_json::Value::String(s) => matches!(s.trim().to_lowercase().as_str(), "true" | "sim" | "yes" | "1"),
        _ => false,
    };
    Ok(Veredito {
        nota: nota.round().clamp(0.0, 10.0) as u8,
        tema: texto_de("tema"),
        resumo: texto_de("resumo"),
        porque: texto_de("porque"),
        caca_clique: sim("caca_clique"),
        desgraca: sim("desgraca"),
        conselho_vazio: sim("conselho_vazio"),
        propaganda: sim("propaganda"),
    })
}

const FORMATO_JSON: &str = r#"Responda só com JSON neste formato:
{"nota": 0-10, "tema": "...", "resumo": "...", "porque": "...", "caca_clique": true/false, "desgraca": true/false, "conselho_vazio": true/false, "propaganda": true/false}"#;

fn instrucoes(cfg: &Config) -> String {
    let temas: Vec<&str> = cfg.temas.iter().map(|t| t.nome.as_str()).collect();
    let gosto = if cfg.ia.gosto.trim().is_empty() {
        String::new()
    } else {
        format!("\nGosto da pessoa, nas palavras dela:\n{}\n", cfg.ia.gosto.trim())
    };
    let nomes: Vec<&str> = cfg
        .filtro
        .idiomas
        .iter()
        .map(|i| match i.as_str() {
            "pt" => "português",
            "en" => "inglês",
            "es" => "espanhol",
            "fr" => "francês",
            "de" => "alemão",
            "it" => "italiano",
            "ja" => "japonês",
            outro => outro,
        })
        .collect();
    let idiomas = match nomes.as_slice() {
        [] => "Ela assiste em qualquer idioma.".to_string(),
        [um] => format!("Ela assiste em {um}."),
        [resto @ .., ultimo] => format!(
            "Ela assiste em {} e em {ultimo}.",
            resto.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", em ")
        ),
    };
    let escrita = if cfg.geral.lingua == "en" { "inglês (English)" } else { "português do Brasil" };
    format!(
        r#"Você é o curador do Garimpo. A pessoa está cansada do YouTube: caça-clique, desgraça, propaganda e vídeo de conselho fazem mal a ela. Ela quer ver só o que vale o tempo. Sua tarefa é ler os dados de UM vídeo e dar uma nota honesta.

Temas que ela acompanha: {temas}. {idiomas}
{gosto}
Nota alta (8 a 10): substância de verdade. Quem fala sabe do assunto ou viveu aquilo. Teste real, viagem filmada com cuidado, explicação clara de ciência ou de como algo funciona, análise de filme com repertório, projeto feito à mão, documentário bem apurado. Criador pequeno com conteúdo excelente merece nota alta, mesmo com poucas visualizações.

Nota média (5 a 6): correto, mas raso, repetido ou sem nada novo.

Nota baixa (0 a 4), e marque o selo certo:
- caca_clique: o título promete mais do que o vídeo entrega, sensacionalismo, exagero, mistério forçado.
- desgraca: tragédia, acidente ou crime como espetáculo, polêmica, briga, fofoca, medo, raiva, fim do mundo.
- conselho_vazio: autoajuda, coach, "hábitos", dinheiro fácil, motivacional, opinião genérica sem base.
- propaganda: publicidade disfarçada, vídeo que existe para vender um produto, lista de links de afiliado.
Também é nota baixa: react, compilação, notícia requentada, vídeo montado por IA sem autor, conteúdo infantil, tema que não tem nada a ver com a lista.

Um selo verdadeiro derruba a nota para 4 ou menos. Avaliação técnica honesta de um produto (moto, carro, aparelho) NÃO é propaganda.
Título exagerado ("o mais perigoso", "o mais misterioso", "a verdade que ninguém mostra", caixa alta para chamar atenção), mesmo quando o conteúdo entrega: tire 2 pontos. A pessoa não quer ser fisgada.
Canal anônimo de narração genérica (voz sem rosto nem autor, imagens de banco, tom de enciclopédia, série de vídeos iguais sobre países ou mistérios, cara de feito por IA): no máximo 6. A nota alta é para quem esteve lá, fez, testou ou estudou de verdade.
Julgue pelo conteúdo da legenda, não pelo título. Sem legenda, seja mais cauteloso: no máximo 7, a não ser que a descrição prove a qualidade.
Fábrica de vídeo: canal com poucos vídeos e quase ninguém assistindo (mediana de dezenas ou poucas centenas de visualizações) que publica explicação genérica ("como funciona um motor", "toda a física em 20 minutos", "ninguém explicou X assim") é quase sempre roteiro feito por IA, por mais denso que pareça: no máximo 5. Criador pequeno que mostra experiência própria (viagem real, oficina, teste feito por ele, opinião com rosto e nome) não cai nessa regra.
Se a pessoa deixou exemplos do que gostou e do que não gostou, use-os para calibrar.

tema: escolha exatamente um destes: {temas}, ou "Outro".
resumo: uma ou duas frases curtas e simples em {escrita}, dizendo o que a pessoa vai ver. Não diga o idioma do vídeo: a tela já mostra.
porque: até 15 palavras, em {escrita}."#,
        temas = temas.join(", "),
    )
}

fn montar_pedido(e: &Entrada<'_>, gostei: &[Exemplo], nao_gostei: &[Exemplo]) -> String {
    let mut s = String::new();
    let lista = |s: &mut String, titulo: &str, xs: &[Exemplo]| {
        if xs.is_empty() {
            return;
        }
        s.push_str(titulo);
        s.push('\n');
        for x in xs {
            s.push_str(&format!("- {} ({})\n", x.titulo, x.canal));
        }
        s.push('\n');
    };
    lista(&mut s, "Vídeos de que a pessoa GOSTOU:", gostei);
    lista(&mut s, "Vídeos de que a pessoa NÃO gostou:", nao_gostei);
    let descricao: String = e.descricao.chars().take(1500).collect();
    let canal = match e.perfil_canal {
        Some((n, m)) => format!("{n} vídeos recentes, mediana de {m} visualizações por vídeo"),
        None => "?".to_string(),
    };
    s.push_str(&format!(
        "<video>\nTítulo: {}\nCanal: {} ({})\nDuração: {} min\nVisualizações: {}\nPublicado: {}\nIdioma: {}\n\nDescrição:\n{}\n\nLegenda:\n{}\n</video>",
        e.titulo,
        e.canal,
        canal,
        e.duracao / 60,
        e.views,
        e.publicado.unwrap_or("?"),
        e.idioma.unwrap_or("?"),
        descricao,
        e.legenda.unwrap_or("(sem legenda)"),
    ));
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_respostas_de_varias_ias() {
        let v = ler_veredito(r#"{"nota": 8, "tema": "Motos", "resumo": "r", "porque": "p", "caca_clique": false, "desgraca": false, "conselho_vazio": false, "propaganda": false}"#).unwrap();
        assert_eq!(v.nota, 8);
        // Cerca de código e texto antes
        let v = ler_veredito("Claro! Aqui está:\n```json\n{\"nota\": \"7\", \"tema\": \"Carros\", \"caca_clique\": \"sim\"}\n```").unwrap();
        assert_eq!((v.nota, v.tema.as_str(), v.caca_clique, v.desgraca), (7, "Carros", true, false));
        // Raciocínio entre <think> (DeepSeek, Qwen) com chaves dentro
        let v = ler_veredito("<think>pensando {nota: 2}</think>{\"nota\": 9.4, \"desgraca\": 1}").unwrap();
        assert_eq!((v.nota, v.desgraca), (9, true));
        // Nota "6/10" e fora da escala
        assert_eq!(ler_veredito(r#"{"nota": "6/10"}"#).unwrap().nota, 6);
        assert_eq!(ler_veredito(r#"{"nota": 15}"#).unwrap().nota, 10);
        assert!(ler_veredito("não sei").is_err());
        assert!(ler_veredito(r#"{"tema": "x"}"#).is_err());
    }

    /// Servidor de mentira no formato da OpenAI: recusa o "responda em JSON",
    /// exige a chave e devolve o conteúdo em pedaços, como algumas IAs fazem.
    #[tokio::test]
    async fn conversa_com_ia_compativel() {
        use axum::{Json, Router, http::HeaderMap, routing::post};
        async fn chat(h: HeaderMap, Json(c): Json<serde_json::Value>) -> axum::response::Response {
            use axum::response::IntoResponse;
            if h.get("authorization").and_then(|v| v.to_str().ok()) != Some("Bearer teste") {
                return (axum::http::StatusCode::UNAUTHORIZED, "sem chave").into_response();
            }
            if c.get("response_format").is_some() {
                return (axum::http::StatusCode::BAD_REQUEST, "response_format not supported").into_response();
            }
            Json(serde_json::json!({
                "choices": [{"message": {"content": [{"type": "text", "text": "<think>hmm</think>```json\n{\"nota\": 8, \"tema\": \"motos\"}\n```"}]}}],
                "usage": {"prompt_tokens": 1000, "completion_tokens": 100}
            }))
            .into_response()
        }
        let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(ouvinte, Router::new().route("/v1/chat/completions", post(chat))).await });

        unsafe { std::env::set_var("GARIMPO_TESTE_CHAVE", "teste") };
        let cfg: Config = toml::from_str(&format!(
            "[ia]\nprovedor = \"compativel\"\nmodelo = \"x\"\nurl = \"http://127.0.0.1:{porta}/v1\"\nchave_env = \"GARIMPO_TESTE_CHAVE\"\npreco_entrada = 1.0\npreco_saida = 10.0\n[[tema]]\nnome = \"Motos\"\nbuscas = {{ pt = [\"moto\"] }}\n"
        ))
        .unwrap();
        let juiz = Juiz::novo(&cfg).unwrap();
        let e = Entrada {
            titulo: "t", canal: "c", duracao: 600, views: 10, publicado: None, idioma: None,
            descricao: "", legenda: None, perfil_canal: None,
        };
        for _ in 0..2 {
            let r = juiz.julgar(&e, &[], &[]).await.unwrap();
            assert_eq!(r.veredito.nota, 8);
            assert!((r.custo - 0.002).abs() < 1e-9);
        }
        assert!(juiz.compativel.as_ref().unwrap().sem_formato.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn nomes_populares() {
        assert_eq!(nome_oficial("ChatGPT"), "openai");
        assert_eq!(nome_oficial("Claude"), "anthropic");
        assert_eq!(nome_oficial("zhipu"), "glm");
        assert_eq!(nome_oficial("xAI"), "grok");
        for (n, _, _) in PROVEDORES {
            assert_eq!(nome_oficial(n), *n);
        }
    }
}
