# Garimpo

**YouTube, but only what is worth your time.**

[Leia em português](README.pt-BR.md)

Garimpo looks for new videos on the topics you enjoy, including creators you have never heard of. An AI reads each video's transcript and gives it a score from 0 to 10. Clickbait, doom, disguised ads, empty advice and AI-generated content farms are left out. What remains shows up in a clean, YouTube-like page with no recommendations feed, no Shorts and no home page algorithm.

It learns from you. When you press Like or Dislike, the AI uses those examples. Channels you like get followed, and channels you block are gone for good.

![Home page with curated videos](docs/inicio.jpg)

| First screen: pick topics and languages | Video page (Portuguese interface) |
|---|---|
| ![First screen](docs/primeira-tela.jpg) | ![Video page](docs/video.jpg) |

<p align="center"><img src="docs/celular.jpg" width="300" alt="Phone view"></p>

## No YouTube account needed

You **don't need a YouTube or Google account**, and you don't need to sign in anywhere. Garimpo reads public search results and transcripts with [yt-dlp](https://github.com/yt-dlp/yt-dlp), and videos play in YouTube's privacy-enhanced player (`youtube-nocookie.com`). Nothing is tied to an account, so your YouTube history and recommendations are not touched.

Run it on a computer with a home internet connection. YouTube often blocks data-center servers (cloud VPS) with a "sign in to confirm you're not a bot" message; home connections work fine.

## How it works

1. **Collect** (free): searches recent videos for each topic in each language you picked, plus new videos from channels you liked. Each round searches a different way (most relevant, newest, next page), so new videos keep coming in.
2. **Quick filter** (free): drops Shorts, live streams, very short videos, languages you don't want, all-caps titles and banned words.
3. **Judge** (AI): reads the title, description and transcript, checks the channel size, gives a score, writes a short summary and flags clickbait, doom, empty advice and ads.
4. **Page**: shows videos scoring 7 or more. The video streams straight from YouTube to your browser; topics, search and likes respond instantly.

The interface comes in **English and Portuguese**. The AI writes its summaries in the language you choose.

## What you need

- [Rust](https://rustup.rs) 1.94 or newer, to build
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), to search videos and transcripts (no Google API key)
- [deno](https://deno.com), recommended by yt-dlp to read YouTube reliably
- An AI: your own API key from any provider below, **or** a model running on your computer

## Install

```bash
git clone https://github.com/skidviciousrsb/garimpo.git
cd garimpo
cargo build --release
mkdir -p ~/.local/bin ~/.config/garimpo
cp target/release/garimpo ~/.local/bin/
cp garimpo.example.toml ~/.config/garimpo/garimpo.toml
```

Pick your AI provider and model in `~/.config/garimpo/garimpo.toml` and save your key (next section). Then start the page:

```bash
cd ~/.config/garimpo
set -a; . ./chave.env; set +a
garimpo -c garimpo.toml serve
```

Open http://127.0.0.1:8470. The **first screen asks what you enjoy**: interface language, topics (21 ready-made ones, or write your own) and video languages. Press Start and Garimpo begins searching right away; the first videos show up within a few minutes. You can change everything later with the gear icon (Settings).

## Your AI key

Garimpo ships with no key. Everyone uses their own, and the cost goes to their own account. It works with any AI, Western or Chinese, as long as it speaks the standard chat API (almost all of them do).

### 1. Pick a provider

| `provedor` | Provider | Key variable |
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
| `openrouter` | OpenRouter (hundreds of models) | `OPENROUTER_API_KEY` |
| `together` | Together AI | `TOGETHER_API_KEY` |
| `perplexity` | Perplexity | `PERPLEXITY_API_KEY` |
| `ollama` | Ollama, on your computer | none |
| `lmstudio` | LM Studio, on your computer | none |
| `compativel` | Any other compatible server (set `url`) | `IA_API_KEY` (optional) |

Common names work too: `chatgpt`, `claude`, `google`, `zhipu`, `moonshot`, `xai`. To use a different variable name, set `chave_env = "MY_VARIABLE"` under `[ia]`.

**Mainland China keys** only work on the China endpoints. Add `url` under `[ia]`:

- Qwen: `url = "https://dashscope.aliyuncs.com/compatible-mode/v1"`
- Kimi: `url = "https://api.moonshot.cn/v1"`
- GLM: `url = "https://open.bigmodel.cn/api/paas/v4"`

### 2. Create the key

Sign up on your provider's developer site, add some credit and create an API key. A few dollars last for months: judging 100 videos with a small model costs well under 10 cents.

### 3. Save the key in a private file

```bash
echo 'DEEPSEEK_API_KEY=paste-your-key-here' > ~/.config/garimpo/chave.env
chmod 600 ~/.config/garimpo/chave.env
```

Use the variable name from the table. **Never** put the key inside `garimpo.toml` or push it to GitHub; `.gitignore` already ignores `*.env` and `garimpo.toml`.

### 4. Set the model and its price

```toml
[ia]
provedor = "deepseek"
modelo = "deepseek-chat"   # the model name exactly as your provider lists it
teto_mensal_usd = 3.0      # monthly spending cap, in US$
preco_entrada = 0.30       # example: US$ per million input tokens (see the provider's pricing page)
preco_saida = 1.20         # example: US$ per million output tokens
```

Fill in the real prices: that is how Garimpo keeps track of the monthly cap. Small, cheap models are enough for this job. The example file uses Anthropic's `claude-haiku-5-5` (US$ 0.10 / 0.50).

### Free option: a model on your computer

```bash
ollama pull qwen3:8b
```

```toml
[ia]
provedor = "ollama"
modelo = "qwen3:8b"
```

Small local models judge worse than the big ones, but cost nothing.

## Usage

```bash
set -a; . ~/.config/garimpo/chave.env; set +a
garimpo -c ~/.config/garimpo/garimpo.toml run     # find new videos and score them
garimpo -c ~/.config/garimpo/garimpo.toml serve   # open the page at http://127.0.0.1:8470
```

Other commands: `coletar` (collect only, free), `julgar` (score only), `lista` (print in the terminal) and `atualizar-canais` (fetch channel pictures).

### On the page

- **A different home page each visit**: the order mixes the AI score, how new the video is and a shuffle. Videos you already saw at the top without opening move down, and videos you watched leave the grid (they go to Continue watching or History). Coming back from a video keeps the same order; click the logo for a fresh mix.
- **Continue watching**: close a video halfway and it comes back at the top of the home page, starting where you stopped. A gold bar under each thumbnail shows how much you have seen.
- **History**: every video you watched, newest first. Remove one, or clear it all.
- **Favorites**: tap Favorite on a video (or in the ⋮ menu) to keep it. Favorites do not change what the AI learns about your taste; only Like and Dislike do.
- **Liked**: the videos you marked with Like.

The menu sits on the left on a computer and at the bottom on a phone. Each profile has its own history and favorites.

### Run on its own

`deploy/` has systemd user services: the page stays on, and a round runs every 6 hours at the lowest priority, so it doesn't slow the computer down. Both read the key from `chave.env`.

```bash
mkdir -p ~/.config/systemd/user
cp deploy/* ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now garimpo-tela.service garimpo-rodada.timer
loginctl enable-linger "$USER"   # keep running after you log out
```

## Profiles and passwords

Several people can share one Garimpo. Each profile has its own topics, languages, taste, likes and blocked channels; AI spending is added up under one monthly cap.

- **Create a profile:** Settings (gear icon) → Profiles → New profile. Only the first profile can do this.
- **Who's watching?** With more than one profile, the page asks who is watching, once per device.
- **Passwords:** under Settings → Your profile, give your profile a name and a password. From then on Garimpo asks for name and password once on each device and remembers it for over a year. The first profile can also set the other profiles' passwords.
- **Forgot it?** On the computer running Garimpo: `garimpo -c garimpo.toml senha "Name"`. `garimpo perfis` lists the profiles.

Five wrong passwords in a row lock that name for 15 minutes.

## Open it from anywhere

Without passwords, keep the page private: use [Tailscale](https://tailscale.com) and set `endereco` under `[web]` to the computer's address on that network (for example `100.x.y.z:8470`). A VPN in the browser may block access to the private network.

To open it on a real domain, from any phone or browser, **set a password on every profile first**. Then use a [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/) (free): it works without a fixed IP address and without opening ports on your router.

```bash
cloudflared tunnel login
cloudflared tunnel create garimpo
cloudflared tunnel route dns garimpo garimpo.your-domain.com
cloudflared tunnel run --url http://127.0.0.1:8470 garimpo
```

## Cost

The monthly cap (`teto_mensal_usd`) is always on. When the month's spending reaches it, Garimpo stops judging until the next month. The footer of the page shows what was spent. In practice each video costs less than a tenth of a US cent with a small model.

## License

MIT.
