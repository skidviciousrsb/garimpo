# Garimpo

**O YouTube só com o que vale a pena.**

O Garimpo procura vídeos novos sobre os temas de que você gosta, inclusive de criadores que você ainda não conhece. Uma IA lê a legenda de cada vídeo e dá uma nota de 0 a 10. Caça-clique, desgraça, propaganda, conselho vazio e vídeos de fábrica feitos por IA ficam de fora. O que sobra aparece numa tela no estilo das plataformas de vídeo, sem recomendações, sem Shorts e sem a página inicial do YouTube.

Ele aprende com você. Quando você marca "Gostei" ou "Não gostei", a IA passa a usar esses exemplos. Os canais de que você gosta entram no seu acompanhamento, e os que você bloqueia somem para sempre.

> **English:** Garimpo finds YouTube videos worth your time. It searches your topics, has an AI read each video's transcript, drops clickbait, doom, ads, empty advice and AI-generated content farms, and shows the rest in a clean video page that learns from your likes. Self-hosted, written in Rust. Bring your own Anthropic API key or run a local model.

## Como funciona

1. **Coleta** (grátis): busca vídeos recentes de cada tema, em cada idioma, e os vídeos novos dos canais de que você gostou.
2. **Filtro rápido** (grátis): descarta Shorts, transmissões ao vivo, vídeos curtos demais, idiomas que você não quer, títulos gritando e palavras proibidas.
3. **Juiz** (IA): lê título, descrição e legenda, olha o tamanho do canal, dá a nota, escreve um resumo curto em português e marca os selos de caça-clique, desgraça, conselho vazio e propaganda.
4. **Tela**: mostra os vídeos com nota 7 ou mais. O vídeo toca direto do YouTube para o seu navegador, no modo sem cookies e sem sugestões no fim. Temas, busca e opiniões respondem na hora.

## O que precisa

- [Rust](https://rustup.rs) 1.94 ou mais novo, para compilar
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), para buscar vídeos e legendas (não precisa de chave do Google)
- [deno](https://deno.com), recomendado pelo yt-dlp para ler o YouTube sem falhas
- Uma IA: a sua chave da Anthropic **ou** um modelo rodando no seu computador (veja abaixo)

## Instalar

```bash
git clone https://github.com/skidviciousrsb/garimpo.git
cd garimpo
cargo build --release
mkdir -p ~/.local/bin ~/.config/garimpo
cp target/release/garimpo ~/.local/bin/
cp garimpo.exemplo.toml ~/.config/garimpo/garimpo.toml
```

Depois abra `~/.config/garimpo/garimpo.toml` e ajuste os temas, as buscas e o seu gosto.

## Sua chave da IA

O Garimpo não vem com chave nenhuma. Cada pessoa usa a sua, e o gasto fica na sua conta.

### Opção 1: Anthropic (recomendada)

1. Entre em [platform.claude.com](https://platform.claude.com) e crie uma conta (é separada da assinatura do Claude.ai).
2. Em **Billing**, coloque crédito. Uns poucos dólares duram meses: avaliar 100 vídeos com o Claude Haiku 5.5 custa menos de 10 centavos de dólar.
3. Em **API keys** ([platform.claude.com/keys/api-keys](https://platform.claude.com/keys/api-keys)), clique em **Create key**, dê um nome (por exemplo `garimpo`) e copie a chave. Ela começa com `sk-ant-` e só aparece uma vez.
4. Guarde a chave num arquivo só seu, que nenhum outro usuário do computador consegue ler:

   ```bash
   echo 'ANTHROPIC_API_KEY=sk-ant-COLE-AQUI' > ~/.config/garimpo/anthropic.env
   chmod 600 ~/.config/garimpo/anthropic.env
   ```

5. Confira no `garimpo.toml`:

   ```toml
   [ia]
   provedor = "anthropic"
   modelo = "claude-haiku-5-5"
   teto_mensal_usd = 3.0
   ```

**Nunca** coloque a chave dentro do `garimpo.toml` nem envie para o GitHub. O arquivo `.gitignore` já ignora `*.env` e `garimpo.toml`.

Dica: na página da Anthropic, em **Limits**, dá para pôr um limite de gasto na própria conta, além do teto do Garimpo.

### Opção 2: modelo no seu computador (sem custo)

Qualquer servidor compatível com a API da OpenAI funciona, como [Ollama](https://ollama.com) ou llama.cpp. Exemplo com o Ollama:

```bash
ollama pull qwen3:8b
```

```toml
[ia]
provedor = "openai"
modelo = "qwen3:8b"
url = "http://localhost:11434/v1"
preco_entrada = 0
preco_saida = 0
```

Modelos pequenos julgam pior que o Claude. Se o servidor pedir chave, coloque `OPENAI_API_KEY=...` no mesmo `anthropic.env`.

## Usar

Para comandos na mão, carregue a chave antes:

```bash
set -a; . ~/.config/garimpo/anthropic.env; set +a
garimpo -c ~/.config/garimpo/garimpo.toml rodar     # busca vídeos novos e a IA dá as notas
garimpo -c ~/.config/garimpo/garimpo.toml servir    # abre a tela em http://127.0.0.1:8470
```

Outros comandos: `coletar` (só busca, grátis), `julgar` (só dá as notas), `lista` (mostra no terminal) e `atualizar-canais` (busca a foto dos canais).

### Rodar sozinho

Em `deploy/` há serviços do systemd: a tela fica sempre ligada e a rodada acontece a cada 6 horas, com prioridade mínima para não pesar no computador. Os serviços já leem a chave do `anthropic.env`.

```bash
mkdir -p ~/.config/systemd/user
cp deploy/* ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now garimpo-tela.service garimpo-rodada.timer
loginctl enable-linger "$USER"   # continua rodando depois que você sai
```

### Ver no celular

A tela não tem senha, então **não a deixe aberta para a internet**. Use uma rede privada, como o [Tailscale](https://tailscale.com): troque `endereco` em `[web]` pelo IP do computador nessa rede (por exemplo `100.x.y.z:8470`). Se o navegador tiver VPN ligada, ela pode impedir o acesso à rede privada.

## Gasto

O teto mensal (`teto_mensal_usd`) é obrigatório. Quando o gasto do mês chega nele, o Garimpo para de julgar até o mês virar. O gasto aparece no rodapé da tela. Na prática, cada vídeo avaliado custa menos de 1 décimo de centavo de dólar.

## Licença

MIT.
