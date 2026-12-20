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

pub struct Juiz {
    cfg: Config,
    anthropic: Option<anthropic::Client>,
    http: reqwest::Client,
    instrucoes: String,
}

impl Juiz {
    pub fn novo(cfg: &Config) -> Result<Self> {
        let anthropic = if cfg.ia.provedor == "anthropic" {
            Some(anthropic::Client::from_env().context(
                "falta a chave da Anthropic: defina ANTHROPIC_API_KEY (ou use provedor = \"openai\" com um modelo local)",
            )?)
        } else {
            None
        };
        Ok(Self {
            instrucoes: instrucoes(cfg),
            cfg: cfg.clone(),
            anthropic,
            http: reqwest::Client::new(),
        })
    }

    pub async fn julgar(&self, e: &Entrada<'_>, gostei: &[Exemplo], nao_gostei: &[Exemplo]) -> Result<Resultado> {
        let pedido = montar_pedido(e, gostei, nao_gostei);
        match self.cfg.ia.provedor.as_str() {
            "anthropic" => self.julgar_anthropic(pedido).await,
            "openai" => self.julgar_openai(pedido).await,
            p => bail!("provedor desconhecido: {p} (use \"anthropic\" ou \"openai\")"),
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

    async fn julgar_openai(&self, pedido: String) -> Result<Resultado> {
        let url = self
            .cfg
            .ia
            .url
            .as_deref()
            .context("provedor \"openai\" precisa de url, por exemplo http://localhost:11434/v1")?;
        let mut req = self.http.post(format!("{}/chat/completions", url.trim_end_matches('/')));
        if let Ok(chave) = std::env::var("OPENAI_API_KEY") {
            req = req.bearer_auth(chave);
        }
        let corpo = serde_json::json!({
            "model": self.cfg.ia.modelo,
            "response_format": {"type": "json_object"},
            "messages": [
                {"role": "system", "content": format!("{}\n\n{}", self.instrucoes, FORMATO_JSON)},
                {"role": "user", "content": pedido},
            ],
        });
        let r: serde_json::Value = req.json(&corpo).send().await?.error_for_status()?.json().await?;
        let texto = r["choices"][0]["message"]["content"].as_str().context("resposta vazia")?;
        let veredito: Veredito = serde_json::from_str(texto).context("a IA não devolveu o formato pedido")?;
        let custo = (r["usage"]["prompt_tokens"].as_f64().unwrap_or(0.0) * self.cfg.ia.preco_entrada
            + r["usage"]["completion_tokens"].as_f64().unwrap_or(0.0) * self.cfg.ia.preco_saida)
            / 1_000_000.0;
        Ok(Resultado { veredito, custo })
    }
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
    format!(
        r#"Você é o curador do Garimpo. A pessoa está cansada do YouTube: caça-clique, desgraça, propaganda e vídeo de conselho fazem mal a ela. Ela quer ver só o que vale o tempo. Sua tarefa é ler os dados de UM vídeo e dar uma nota honesta.

Temas que ela acompanha: {temas}. Ela assiste em português e em inglês.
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
resumo: uma ou duas frases curtas e simples em português do Brasil, dizendo o que a pessoa vai ver. Não diga o idioma do vídeo: a tela já mostra.
porque: até 15 palavras, em português do Brasil."#,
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
