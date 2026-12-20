# Garimpo

O YouTube só com o que vale a pena.

O Garimpo procura vídeos novos sobre os temas de que você gosta, inclusive de criadores que você ainda não conhece. Uma IA lê a legenda de cada vídeo e dá uma nota. Caça-clique, desgraça, propaganda e conselho vazio ficam de fora. O que sobra aparece numa tela simples, sem recomendações, sem Shorts e sem a página inicial do YouTube.

Ele aprende com você. Quando você marca "Gostei" ou "Não gostei", a IA passa a usar esses exemplos. Os canais que acertam entram no seu acompanhamento, e os que você bloqueia somem para sempre.

*English: Garimpo finds YouTube videos worth your time. It searches your topics, has an AI read each video's transcript, drops clickbait, doom, ads and empty advice, and shows the rest in a clean page that learns from your likes. Self-hosted, written in Rust.*

## Como funciona

1. **Coleta** (grátis): busca vídeos recentes de cada tema, em cada idioma, e lê os vídeos novos dos canais que já se mostraram bons.
2. **Filtro rápido** (grátis): descarta Shorts, transmissões ao vivo, vídeos curtos demais, títulos gritando e palavras proibidas.
3. **Juiz** (IA): lê título, descrição e legenda, dá nota de 0 a 10, escreve um resumo curto e marca os selos de caça-clique, desgraça, conselho vazio e propaganda.
4. **Tela**: mostra os vídeos com nota 7 ou mais. O player usa o modo sem cookies do YouTube e não mostra sugestões no fim.

## O que precisa

- Rust 1.94 ou mais novo (para compilar)
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) (busca e legendas, sem chave do Google)
- [deno](https://deno.com), recomendado pelo yt-dlp para ler o YouTube sem falhas
- Uma IA:
  - **Anthropic**: crie uma chave em console.anthropic.com e coloque em `ANTHROPIC_API_KEY`. Com o Claude Haiku 5.5, julgar 100 vídeos custa alguns centavos de dólar.
  - **Modelo local**: qualquer servidor compatível com a API da OpenAI (Ollama, llama.cpp). Use `provedor = "openai"` e `url`.

## Instalar

```bash
cargo build --release
cp target/release/garimpo ~/.local/bin/
mkdir -p ~/.config/garimpo
cp garimpo.exemplo.toml ~/.config/garimpo/garimpo.toml   # ajuste temas e gosto
```

## Usar

```bash
garimpo -c ~/.config/garimpo/garimpo.toml coletar   # busca vídeos novos
garimpo -c ~/.config/garimpo/garimpo.toml julgar    # a IA dá as notas
garimpo -c ~/.config/garimpo/garimpo.toml rodar     # os dois em seguida
garimpo -c ~/.config/garimpo/garimpo.toml lista     # lista no terminal
garimpo -c ~/.config/garimpo/garimpo.toml servir    # abre a tela
```

Para rodar sozinho, há serviços do systemd em `deploy/`: a tela fica sempre ligada e a rodada acontece a cada 6 horas, com prioridade mínima para não pesar no computador.

```bash
cp deploy/* ~/.config/systemd/user/
echo 'ANTHROPIC_API_KEY=...' > ~/.config/garimpo/anthropic.env && chmod 600 ~/.config/garimpo/anthropic.env
systemctl --user daemon-reload
systemctl --user enable --now garimpo-tela.service garimpo-rodada.timer
```

A tela abre em `127.0.0.1:8470`. Para ver no celular, use uma rede privada como o Tailscale e troque `endereco` em `[web]`. Não deixe a tela aberta para a internet: ela não tem senha.

## Gasto

O teto mensal (`teto_mensal_usd`) é obrigatório. Quando o gasto do mês chega nele, o Garimpo para de julgar até o mês virar. O gasto aparece no rodapé da tela.

## Licença

MIT.
