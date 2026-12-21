# Garimpo

**O YouTube só com o que vale a pena.**

[Read in English](README.md)

O Garimpo procura vídeos novos sobre os assuntos de que você gosta, inclusive de criadores que você ainda não conhece. Uma IA lê a legenda de cada vídeo e dá uma nota de 0 a 10. Caça-clique, desgraça, propaganda disfarçada, conselho vazio e vídeos de fábrica feitos por IA ficam de fora. O que sobra aparece numa tela no estilo das plataformas de vídeo, sem recomendações, sem Shorts e sem a página inicial do YouTube.

Ele aprende com você. Quando você marca Gostei ou Não gostei, a IA passa a usar esses exemplos. Os canais de que você gosta entram no seu acompanhamento, e os que você bloqueia somem para sempre.

![Página inicial com os vídeos garimpados](docs/inicio.jpg)

| Primeira tela: assuntos e idiomas | Página do vídeo (tela em português) |
|---|---|
| ![Primeira tela](docs/primeira-tela.jpg) | ![Página do vídeo](docs/video.jpg) |

<p align="center"><img src="docs/celular.jpg" width="300" alt="Tela no celular"></p>

## Não precisa de conta do YouTube

Você **não precisa de conta do YouTube nem do Google**, e não precisa entrar (fazer login) em lugar nenhum. O Garimpo lê as buscas e as legendas públicas com o [yt-dlp](https://github.com/yt-dlp/yt-dlp), e os vídeos tocam no player do YouTube com privacidade reforçada (`youtube-nocookie.com`). Nada fica ligado a uma conta: o seu histórico e as suas recomendações do YouTube não mudam.

Rode num computador com internet de casa. O YouTube costuma bloquear servidores de nuvem (VPS) com a mensagem "faça login para confirmar que você não é um robô"; internet de casa funciona bem.

## Como funciona

1. **Coleta** (grátis): busca vídeos recentes de cada assunto, em cada idioma escolhido, e os vídeos novos dos canais de que você gostou. A cada rodada a busca muda de jeito (mais relevantes, mais novos, página seguinte), para sempre chegar vídeo novo.
2. **Filtro rápido** (grátis): descarta Shorts, transmissões ao vivo, vídeos curtos demais, idiomas que você não quer, títulos gritando e palavras proibidas.
3. **Juiz** (IA): lê título, descrição e legenda, olha o tamanho do canal, dá a nota, escreve um resumo curto e marca caça-clique, desgraça, conselho vazio e propaganda.
4. **Tela**: mostra os vídeos com nota 7 ou mais. O vídeo toca direto do YouTube para o seu navegador; assuntos, busca e opiniões respondem na hora.

A tela existe em **português e inglês**. A IA escreve os resumos na língua que você escolher.

## O que precisa

- [Rust](https://rustup.rs) 1.94 ou mais novo, para compilar
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), para buscar vídeos e legendas (sem chave do Google)
- [deno](https://deno.com), recomendado pelo yt-dlp para ler o YouTube sem falhas
- Uma IA: a sua chave de qualquer empresa da lista abaixo, **ou** um modelo rodando no seu computador

## Instalar

```bash
git clone https://github.com/skidviciousrsb/garimpo.git
cd garimpo
cargo build --release
mkdir -p ~/.local/bin ~/.config/garimpo
cp target/release/garimpo ~/.local/bin/
cp garimpo.exemplo.toml ~/.config/garimpo/garimpo.toml
```

Escolha a IA e o modelo em `~/.config/garimpo/garimpo.toml` e guarde a sua chave (próxima seção). Depois abra a tela:

```bash
cd ~/.config/garimpo
set -a; . ./chave.env; set +a
garimpo -c garimpo.toml servir
```

Abra http://127.0.0.1:8470. A **primeira tela pergunta do que você gosta**: língua da tela, assuntos (21 prontos, ou escreva o seu) e idiomas dos vídeos. Toque em Começar e o Garimpo já começa a procurar; os primeiros vídeos aparecem em alguns minutos. Dá para mudar tudo depois, na engrenagem (Ajustes).

## Sua chave da IA

O Garimpo não vem com chave nenhuma. Cada pessoa usa a sua, e o gasto fica na sua conta. Funciona com qualquer IA, ocidental ou chinesa, desde que ela fale o padrão de chat (quase todas falam).

### 1. Escolha a IA

| `provedor` | Empresa | Nome da chave |
|---|---|---|
| `anthropic` | Anthropic (Claude) | `ANTHROPIC_API_KEY` |
| `openai` | OpenAI (ChatGPT) | `OPENAI_API_KEY` |
| `gemini` | Google Gemini | `GEMINI_API_KEY` |
| `deepseek` | DeepSeek | `DEEPSEEK_API_KEY` |
| `qwen` | Alibaba Qwen (DashScope) | `DASHSCOPE_API_KEY` |
| `kimi` | Moonshot Kimi | `MOONSHOT_API_KEY` |
| `glm` | Zhipu GLM (Z.ai) | `ZAI_API_KEY` |
| `mistral` | Mistral | `MISTRAL_API_KEY` |
| `groq` | Groq | `GROQ_API_KEY` |
| `grok` | xAI Grok | `XAI_API_KEY` |
| `openrouter` | OpenRouter (centenas de modelos) | `OPENROUTER_API_KEY` |
| `together` | Together AI | `TOGETHER_API_KEY` |
| `perplexity` | Perplexity | `PERPLEXITY_API_KEY` |
| `ollama` | Ollama, no seu computador | nenhuma |
| `lmstudio` | LM Studio, no seu computador | nenhuma |
| `compativel` | Qualquer outro servidor compatível (preencha `url`) | `IA_API_KEY` (opcional) |

Os nomes populares também valem: `chatgpt`, `claude`, `google`, `zhipu`, `moonshot`, `xai`. Para usar outro nome de variável, ponha `chave_env = "MINHA_VARIAVEL"` em `[ia]`.

**Chaves da China continental** só funcionam nos endereços chineses. Acrescente `url` em `[ia]`:

- Qwen: `url = "https://dashscope.aliyuncs.com/compatible-mode/v1"`
- Kimi: `url = "https://api.moonshot.cn/v1"`
- GLM: `url = "https://open.bigmodel.cn/api/paas/v4"`

### 2. Crie a chave

Crie uma conta na página de desenvolvedores da empresa escolhida, coloque crédito e crie uma chave de API. Uns poucos dólares duram meses: avaliar 100 vídeos com um modelo pequeno custa bem menos de 10 centavos de dólar.

Exemplo com a Anthropic: entre em [platform.claude.com](https://platform.claude.com) (conta separada da assinatura do Claude.ai), coloque crédito em **Billing** e crie a chave em **API keys** ([platform.claude.com/keys/api-keys](https://platform.claude.com/keys/api-keys)). Ela começa com `sk-ant-` e só aparece uma vez.

### 3. Guarde a chave num arquivo só seu

```bash
echo 'ANTHROPIC_API_KEY=cole-aqui' > ~/.config/garimpo/chave.env
chmod 600 ~/.config/garimpo/chave.env
```

Use o nome da tabela. **Nunca** coloque a chave dentro do `garimpo.toml` nem envie para o GitHub; o `.gitignore` já ignora `*.env` e `garimpo.toml`.

### 4. Informe o modelo e o preço

```toml
[ia]
provedor = "anthropic"
modelo = "claude-haiku-5-5"   # o nome do modelo exatamente como a empresa mostra
teto_mensal_usd = 3.0         # teto de gasto por mês, em dólares
preco_entrada = 0.10          # dólares por milhão de tokens de entrada (página de preços da empresa)
preco_saida = 0.50            # dólares por milhão de tokens de saída
```

Preencha os preços certos: é com eles que o Garimpo controla o teto do mês. Modelos pequenos e baratos dão conta do trabalho.

### Opção grátis: modelo no seu computador

```bash
ollama pull qwen3:8b
```

```toml
[ia]
provedor = "ollama"
modelo = "qwen3:8b"
```

Modelos pequenos no computador julgam pior que os grandes, mas não custam nada.

## Usar

```bash
set -a; . ~/.config/garimpo/chave.env; set +a
garimpo -c ~/.config/garimpo/garimpo.toml rodar    # busca vídeos novos e a IA dá as notas
garimpo -c ~/.config/garimpo/garimpo.toml servir   # abre a tela em http://127.0.0.1:8470
```

Outros comandos: `coletar` (só busca, grátis), `julgar` (só dá as notas), `lista` (mostra no terminal) e `atualizar-canais` (busca a foto dos canais).

### Na tela

- **Página inicial diferente a cada visita**: a ordem mistura a nota da IA, quão novo é o vídeo e um sorteio. O que você já viu no alto sem abrir vai descendo, e o que você assistiu sai da grade (vai para Continuar assistindo ou Histórico). Voltar de um vídeo mantém a mesma ordem; clique no logotipo para uma mistura nova.
- **Continuar assistindo**: fechou o vídeo no meio, ele volta no alto da página inicial e recomeça de onde você parou. Uma barra dourada embaixo da capa mostra quanto você já viu.
- **Histórico**: todos os vídeos que você assistiu, do mais recente para o mais antigo. Dá para tirar um ou limpar tudo.
- **Favoritos**: toque em Favoritar no vídeo (ou no menu ⋮) para guardar. Favorito não muda o que a IA aprende do seu gosto; só Gostei e Não gostei mudam.
- **Gostei**: os vídeos que você marcou com Gostei.

O menu fica à esquerda no computador e embaixo no celular. Cada perfil tem o próprio histórico e os próprios favoritos.

### Rodar sozinho

Em `deploy/` há serviços do systemd: a tela fica sempre ligada e a rodada acontece a cada 6 horas, com prioridade mínima para não pesar no computador. Os dois leem a chave do `chave.env`.

```bash
mkdir -p ~/.config/systemd/user
cp deploy/* ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now garimpo-tela.service garimpo-rodada.timer
loginctl enable-linger "$USER"   # continua rodando depois que você sai
```

## Perfis e senhas

Várias pessoas podem dividir um Garimpo. Cada perfil tem os próprios assuntos, idiomas, gosto, opiniões e canais bloqueados; o gasto com a IA é somado num teto só por mês.

- **Criar perfil:** Ajustes (engrenagem) → Perfis → Novo perfil. Só o primeiro perfil pode criar.
- **Quem está assistindo?** Com mais de um perfil, a tela pergunta quem está assistindo, uma vez em cada aparelho.
- **Senha:** em Ajustes → Seu perfil, dê um nome e uma senha ao seu perfil. A partir daí o Garimpo pede nome e senha uma vez em cada aparelho e lembra por mais de um ano. O primeiro perfil também pode pôr a senha dos outros.
- **Esqueceu?** No computador onde o Garimpo roda: `garimpo -c garimpo.toml senha "Nome"`. `garimpo perfis` mostra os perfis.

Cinco senhas erradas seguidas travam aquele nome por 15 minutos.

## Abrir de qualquer lugar

Sem senha, mantenha a tela privada: use o [Tailscale](https://tailscale.com) e troque `endereco` em `[web]` pelo endereço do computador nessa rede (por exemplo `100.x.y.z:8470`). VPN ligada no navegador pode impedir o acesso à rede privada.

Para abrir num domínio de verdade, de qualquer celular ou navegador, **ponha senha em todos os perfis antes**. Depois use um [túnel da Cloudflare](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/) (grátis): funciona sem IP fixo e sem abrir porta no roteador.

```bash
cloudflared tunnel login
cloudflared tunnel create garimpo
cloudflared tunnel route dns garimpo garimpo.seu-dominio.com
cloudflared tunnel run --url http://127.0.0.1:8470 garimpo
```

## Gasto

O teto mensal (`teto_mensal_usd`) está sempre ligado. Quando o gasto do mês chega nele, o Garimpo para de julgar até o mês virar. O gasto aparece no rodapé da tela. Na prática, cada vídeo avaliado custa menos de 1 décimo de centavo de dólar com um modelo pequeno.

## Licença

MIT.
