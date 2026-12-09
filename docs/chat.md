# The chat

Type what you want done, and an assistant does it with MurmelCraft's own
tools: the same tools as the menus, the keys, the command line and the
MCP server. Each call shows as one short row in the chat; what you cannot
take back asks you first.

> **Where this stands.** This guide grows with the chat. Now on `main`
> (or on the branch under test): the chat panel, the offline *Typed
> commands* assistant, Claude Code on this computer, local models
> (Ollama, LM Studio and other OpenAI-compatible servers), the Claude
> API and the OpenAI API with your own key, OpenAI Codex with your
> ChatGPT sign-in, KoflCraft and FoehnCraft driven from the same chat,
> the approval rules, the chats kept in the session, and *Ratsch*, the
> small standalone chat window with the logos of all three programs.

- [Open the chat](#open-the-chat)
- [Choose an assistant](#choose-an-assistant)
- [Typed commands, offline](#typed-commands-offline)
- [Claude Code](#claude-code)
- [Local models](#local-models)
- [The Claude API and the OpenAI API, with your key](#the-claude-api-and-the-openai-api-with-your-key)
- [OpenAI Codex](#openai-codex)
- [KoflCraft and FoehnCraft in the chat](#koflcraft-and-foehncraft-in-the-chat)
- [Ratsch, the standalone chat window](#ratsch-the-standalone-chat-window)
- [What runs and what asks](#what-runs-and-what-asks)
- [The project folder](#the-project-folder)
- [Reading a chat](#reading-a-chat)
- [Undo, sessions and privacy](#undo-sessions-and-privacy)
- [The chat from the command line and from agents](#the-chat-from-the-command-line-and-from-agents)
- [Settings](#settings)
- [Troubleshooting](#troubleshooting)

## Open the chat

Press **Shift + S**, or choose **Window ▸ Chat**, or search for *Chat*
with **S**. The panel docks at the right edge of the window; drag its
edge to make it wider. Press Shift + S again to close it; the chat stays.

Type a line and press **Enter**. **Shift + Enter** starts a new line in
the same message. While the assistant answers, the input is greyed and
**Stop** ends the answer (a call already running finishes first). F6
reaches the chat like every other part of the window.

*New chat* starts an empty chat; the list beside it brings back an older
one of this session.

## Choose an assistant

The *Assistant* list at the top of the panel chooses who answers. Your
choice is kept in `settings.toml` and used for the next line.

| Assistant | Needs | Understands | Status |
|---|---|---|---|
| Typed commands (offline) | nothing | the short commands of the search | ready |
| Claude Code | Claude Code installed and signed in | sentences, pictures | ready |
| Local model | Ollama, LM Studio or another compatible server | sentences | ready |
| Claude API (your key) | an Anthropic API key, kept in the system's keychain | sentences, pictures | ready |
| OpenAI API (your key) | an OpenAI API key, kept in the system's keychain | sentences, pictures | ready |
| OpenAI Codex | Codex installed and signed in with ChatGPT | sentences, pictures | ready |

## Typed commands, offline

The offline assistant needs no account and no network: each line is one
of the short commands of the search ([palette.md](../assets/help/en/palette.md)
in the help, *Search and typed commands*). Several lines, or commands
parted by `;`, run one after the other:

```text
view top; fit
slice z 0.3; threshold 70
hide outlet walls
colour field p
slice.set axis=y count=3
```

A line it cannot read is answered with what was wrong and the nearest
commands it knows (`slcie z` → *Did you mean `slice`?*).

## Claude Code

Claude Code runs on your computer with your own Claude sign-in (Pro,
Max, Team or Enterprise, or a Console account), so MurmelCraft stores no
key. Set it up once:

1. Install it: see [claude.com/claude-code](https://claude.com/claude-code)
   (on macOS and Linux `curl -fsSL https://claude.ai/install.sh | bash`).
2. Start `claude` once in a terminal and sign in. Then quit it.
3. In the chat panel choose *Claude Code* as the assistant.

If the list shows Claude Code greyed out, MurmelCraft did not find the
program. It looks in the `PATH`, `~/.local/bin`, `~/.claude/local`,
`/opt/homebrew/bin` and `/usr/local/bin` (a window started from the
Dock or Finder has a short `PATH`). Set `MURMEL_CLAUDE` to the full path
of `claude` if it is elsewhere.

Now write in sentences: *colour the mesh by cell quality and show me the
worst cells*, *put three slices across the box and save a picture*.
Claude Code answers with text and calls MurmelCraft's tools; with
*Pictures* on it can look at the view (`view.screenshot`) to check its
work.

**How it runs.** Each chat starts one `claude -p` in the background,
with only MurmelCraft's tools: its own tools (shell, files, web) are off,
and its only MCP server is MurmelCraft's chat relay, which hands every
call back to the chat. So every call is judged by the rules below, shows
as a row and is an undo step, exactly as with the other assistants.
Claude Code starts in a folder of its own (in the system's temporary
folder), so no project's settings, hooks or MCP servers load. The chat
keeps Claude Code's session id: after *Stop*, or when you load the
session again later, the next line goes on with the same conversation.

What goes to Anthropic: your lines, the descriptions of MurmelCraft's
tools, each call's result and, with *Pictures* on, the pictures of the
view the tools made. Tokens show under the chat.

## Local models

A model on your own computer answers without an account, and nothing
leaves the computer. MurmelCraft speaks the OpenAI Chat Completions API,
which Ollama, LM Studio, llama.cpp's `llama-server`, vLLM and others
offer.

1. Install [Ollama](https://ollama.com) or [LM Studio](https://lmstudio.ai).
2. Download a model that can call tools, for example
   `ollama pull qwen3` (or in LM Studio, a model marked *Tool use*, and
   start its server on the *Developer* tab).
3. In the chat panel choose *Local model*; the *Model* list shows the
   models of the servers that answer. *Default* takes the first.

MurmelCraft finds Ollama at `http://127.0.0.1:11434/v1` and LM Studio at
`http://127.0.0.1:1234/v1` by itself. For another server name its
address up to `/v1`:

```sh
murmel call settings.set_chat --input '{"local_url": "http://127.0.0.1:8080/v1"}'
```

or in `settings.toml`:

```toml
[chat]
provider = "local"
local_url = "http://127.0.0.1:8080/v1"
models = { local = "qwen3:14b" }
```

**Tools at once and by search.** A local model gets about 30 core tools
(open, views, colours, slices, clip planes, pictures, undo, help) with
every request, and two more, `tools_search` and `tools_call`, to find and
use the other 120. So a small model is not handed every tool with each
line. Bigger models (14 B and up) pick tools much more reliably than
small ones.

**Pictures.** With *Pictures* on, the pictures the tools make go to the
model after the tool results; switch *Pictures* off for a model that
cannot see, which may otherwise refuse the request.

## The Claude API and the OpenAI API, with your key

With an API key MurmelCraft talks to the service itself, without Claude
Code or another program in between. You pay the service for what you
use, by the token; the chat shows the tokens and what they cost.

**Get a key.** For Claude, sign in at
[platform.claude.com](https://platform.claude.com), open *API keys* and
create one (it starts with `sk-ant-`). For OpenAI, sign in at
[platform.openai.com](https://platform.openai.com), open *API keys* and
create one (it starts with `sk-`). Both services need credit on the
account before they answer.

**Give it to MurmelCraft**, in one of two ways (the maintainer's choice of
2026-12-09):

1. *In the chat panel.* Choose *Claude API (your key)* or *OpenAI API
   (your key)* as the assistant. An *API key* field shows below the
   list: paste the key and press *Keep in keychain*. The key goes into
   your system's keychain: Keychain on macOS (it shows as *MurmelCraft*),
   Credential Manager on Windows, and the Secret Service on Linux (GNOME
   Keyring or KWallet). From then on the field shows only the key's last
   four characters, and *Forget* takes it out of the keychain again.
2. *In the environment.* Set `ANTHROPIC_API_KEY` or `OPENAI_API_KEY`
   before you start MurmelCraft. The environment variable wins over a key
   in the keychain; the panel then says *from the environment*.

The key never goes into `settings.toml`, a session file, a chat, a log or
a tool's result: those show only its last four characters. On the
command line, prefer the environment variable, because a key typed into
`murmel call chat.set_key` stays in your shell's history:

```sh
export ANTHROPIC_API_KEY=sk-ant-…
murmel call settings.set_chat --input '{"provider": "anthropic"}'
```

**Models.** The *Model* list offers, for the Claude API, Claude Sonnet
5.5 (the default), Opus 5.5, Haiku 5.5 and Fable 5.2; for OpenAI,
GPT-6.2 Sol (the default) and GPT-6.2 Astra. Like the local models, both
get the core tools with every request and find the others with tool
search, and with *Pictures* on they see the pictures the tools make.

**Tokens and cost.** Below the chat the panel shows the tokens sent and
received and what they cost at the service's list prices, for example
*tokens 12400 in, 310 out, cost $0.028*. What a service actually bills
can differ a little (discounts, long-prompt rates); its own console is
the reference. The Claude API keeps the tools and the instructions in
its prompt cache, so the second and later requests of a chat cost less.

**A cap on the cost.** Give a chat a ceiling in dollars:

```sh
murmel call settings.set_chat --input '{"cost_cap_usd": 2}'
```

or `cost_cap_usd = 2.0` under `[chat]` in `settings.toml`. When a chat
passes it, the answer under way stops with a note (*stopped at the cost
cap*), and the chat takes no more lines; *New chat* starts again from
zero. `0` means no cap, the default. The panel shows the cap beside the
cost (*$0.84 / $2.00*).

## OpenAI Codex

Codex runs on your computer with your own ChatGPT sign-in (Plus, Pro,
Business, Edu or Enterprise), so MurmelCraft stores no key; what you do
counts against your ChatGPT plan's Codex limits. Set it up once:

1. Install it: `npm install -g @openai/codex`, or `brew install codex`
   on macOS (see [developers.openai.com/codex](https://developers.openai.com/codex)).
2. Start `codex` once in a terminal and choose *Sign in with ChatGPT*.
   Then quit it.
3. In the chat panel choose *OpenAI Codex* as the assistant.

If the list shows Codex greyed out, MurmelCraft did not find the
program. It looks in the `PATH`, `~/.local/bin`, `~/.npm-global/bin`,
`/opt/homebrew/bin` and `/usr/local/bin`. Set `MURMEL_CODEX` to the full
path of `codex` if it is elsewhere.

**How it runs.** Each chat starts one `codex app-server` in the
background and talks to it the way Codex's own IDE extension does. It
starts with only MurmelCraft's tools:

- Codex's shell, image viewer, apps and web search are switched off;
- its only MCP server is MurmelCraft's chat relay, which hands every call
  back to the chat, so every call is judged by the rules below, shows as
  a row and is an undo step;
- the MCP servers of your own `~/.codex/config.toml` (for example the
  `murmelcraft` server from the README) are switched off for this run
  only; your file is not changed;
- its own sandbox is read-only, and if Codex still asks to run a command
  or change a file, MurmelCraft says no.

Codex starts in a folder of its own (in the system's temporary folder).
The chat keeps Codex's thread id: after *Stop*, or when you load the
session again later, the next line goes on with the same thread.

**Model.** Codex uses the model of your Codex configuration (`model` in
`~/.codex/config.toml`). To choose another for the chat only, name it:
`murmel call settings.set_chat --input '{"provider": "codex", "model": "gpt-6.2-sol"}'`.
Tokens show below the chat; there is no cost, as the ChatGPT plan pays.

What goes to OpenAI: your lines, the descriptions of MurmelCraft's
tools, each call's result and, with *Pictures* on, the pictures the
tools make.

## KoflCraft and FoehnCraft in the chat

With an assistant that understands sentences (every one but *Typed
commands*), the chat drives all three programs: *mesh the duct in
geometry/duct.step with three prism layers, run the cold-flow case on
it, then show me the pressure on a slice*. MurmelCraft is the hub (the
maintainer's choice of 2026-12-09): it starts KoflCraft's and
FoehnCraft's own MCP servers for the project and hands their tools to
the assistant beside its own, so every call of every program is judged
by the same rules, shows as a row in the same chat and stops with the
same *Stop*.

**What you need.** KoflCraft and FoehnCraft installed, for example with
Kraxn, so that `kofl` and `foehn` are on the `PATH` (or in
`~/.local/bin`, `~/.cargo/bin`, `/opt/homebrew/bin` or `/usr/local/bin`).
Set `MURMEL_KOFL` or `MURMEL_FOEHN` to a program's full path if it is
elsewhere. A program that is not installed is simply left out.

**How it runs.** On the first line of a chat MurmelCraft starts

```sh
kofl mcp  --read-root PROJECT --write-root PROJECT/meshes
foehn mcp --read-root PROJECT --write-root PROJECT/runs --policy CONFIG/programs/foehn-mcp.toml
```

where `PROJECT` is the chat's project folder (see
[The project folder](#the-project-folder)). KoflCraft writes meshes only
in `meshes/`, FoehnCraft runs cases only in `runs/`; both may read the
whole project. Their tools appear as `kofl.mesh.build`,
`foehn.run.start` and so on (`kofl__mesh__build` for services whose tool
names cannot hold a dot). Local models and the services with a key find
them with tool search; Claude Code and Codex see them all.

**Kinds.** A program's read-only tool (as its server marks it) *looks*
and runs; a build, a generation, a run, a post-processing pass or a
sweep is a *long job* and asks first; anything else *writes* in the
program's folder and runs. A program's own question (KoflCraft's *start
this build beyond the limits?*, FoehnCraft's action table) is answered
for you: yes when you allowed the call on its card, or its kind with
*Always allow*; no otherwise. So a program never does more than you
allowed in the chat.

**Long jobs.** A build or a run goes on in the background: the window
stays free, the call's row shows the program's progress (*35% meshing*),
and the assistant waits for the result. *Stop* tells the program to
cancel the call under way.

**No size limit on files.** The chat never carries a file: it hands a
program the file's *name*, and the program reads the file itself from the
disk. So an STL or a mesh may be as large as the program can take.
KoflCraft's server has limits of its own for assistants it does not know
(8 MiB per file, 200,000 facets for the patch tools, 20,000 sites);
MurmelCraft lifts them with a policy file, `kofl-mcp.toml`, in its settings
folder (`programs/`). The file is written when missing, and the one an
earlier version wrote (64 MiB) is replaced; a file you edited is kept. A
build over KoflCraft's cell or output estimate still asks first, on a card
in the chat.

`chat.list` says which programs run for the chat, with how many tools,
and why one did not start.

## Ratsch, the standalone chat window

*Ratsch* (Austrian for a chat) is the same chat in a small window of its
own, for when you want to talk to all three programs without the viewer
in front: MurmelCraft, KoflCraft and FoehnCraft side by side, with their
logos across the top.

**Start it.** `ratsch` lies beside `murmelcraft` and `murmel` (in a
release folder, or in `target/release` after `cargo build --release`).
`ratsch --project DIR` starts in the project folder `DIR`; without it
Ratsch opens the folder used last. Choose another with *Choose…* in the
*Project folder* row.

**The top row.** Each program's logo with what it can do now:

| Shown | Means |
|---|---|
| *drives the open window · 152 tools* | MurmelCraft: a MurmelCraft window is open, so every call goes to that window (you see the view change, and each change is an undo step there) |
| *headless (no window open) · 152 tools* | MurmelCraft: no window is open, so its calls run on a session without a window; pictures still come back to the assistant |
| *found* | the program is installed; it starts with the first line you send |
| *found · 53 tools* | it runs for this project folder |
| *not installed* | not found: install it (for example with Kraxn) or name it with the variable below |

The row is looked at again every few seconds, so a MurmelCraft window
opened after Ratsch is used from the next line on.

**How it runs.** Ratsch is a hub like MurmelCraft's window, with
MurmelCraft itself as a third program. On the first line it starts, for
the project folder `PROJECT`:

```sh
murmel mcp [--live] --root PROJECT
kofl mcp   --read-root PROJECT --write-root PROJECT/meshes
foehn mcp  --read-root PROJECT --write-root PROJECT/runs --policy CONFIG/programs/foehn-mcp.toml
```

`--live` is there while a MurmelCraft window is open (the live bridge,
[mcp.md](mcp.md); macOS and Linux). MurmelCraft's tools appear as
`murmel.view.fit`, `murmel.mesh.open` and so on, with the same kinds as
in the window (closing, loading and settings ask first; the chat's own
tools are left out). Every call is judged by the same rules
([What runs and what asks](#what-runs-and-what-asks)), with
`murmel-agents.toml` in the project folder, so *Always allow* in Ratsch
also counts in MurmelCraft's window, and the other way round.

**Assistants.** Claude Code, local models, the Claude API and the OpenAI
API with your key, and OpenAI Codex, set up as in the sections above.
Keys are the same keychain entries as in MurmelCraft's window: a key
kept in one is there in the other. The offline *Typed commands* need
MurmelCraft's window (they read its short commands).

**What is kept.** In MurmelCraft's settings folder (`~/Library/Application
Support/MurmelCraft` on macOS, `%APPDATA%\MurmelCraft` on Windows,
`~/.config/murmelcraft` on Linux; `MURMEL_CONFIG_DIR` names another):

- `ratsch.toml`: the assistant, its model, the pictures switch, the cost
  cap (`cost_cap_usd`), the project folder used last and the theme;
- `ratsch-chats.json`: the chats of each project folder; they come back
  when you open that folder again.

Never keys, never pictures.

**Programs elsewhere.** `MURMEL_CLI`, `MURMEL_KOFL` and `MURMEL_FOEHN`
name `murmel`, `kofl` and `foehn` by their full path. Without them Ratsch
looks beside itself (MurmelCraft only), then on the `PATH`, in
`~/.local/bin`, `~/.cargo/bin`, `/opt/homebrew/bin` and `/usr/local/bin`.

## What runs and what asks

Every call is judged before it runs (the maintainer's choice of
2026-12-09), by its kind:

| Kind | Examples | Rule |
|---|---|---|
| Look | turn the view, colour, slice, read a file in the project | runs |
| Write | a new picture or file in `exports/`, `meshes/` or `runs/` | runs |
| Overwrite or close | replace a file, close the mesh, load a session, change a setting, edit patches | asks |
| Long job | a movie, a blocked copy of a mesh, a FoehnCraft post run | asks |
| Outside the project | any path outside the project folder | refused, always |

A call that asks shows a card: **Allow once** (Enter), **Always allow**
or **Refuse** (Esc). *Always allow* allows that kind from now on in this
project and writes it to `murmel-agents.toml` beside the session:

```toml
# What the chat's assistant may do without asking, by kind of call.
[actions]
overwrite = "allow"
long = "ask"
```

Edit the file to change the rules (`allow`, `ask` or `refuse` for
`look`, `write`, `overwrite` and `long`). `outside` is always refused,
whatever the file says. Delete the file to go back to the defaults.

At most 60 calls run in one answer; the rest are refused, so a confused
assistant cannot loop for ever.

## The project folder

The assistant works in one folder: the folder of the session file saved
or loaded last, or else the folder of the open mesh. It reads files there
and below, and writes new files only in its `exports/`, `meshes/` and
`runs/` subfolders (created when needed). A bare file name such as
`flow.png` goes to `exports/flow.png`. With no session and no mesh there
is no project folder, and every call that names a path is refused: open
a mesh or save the session first.

## Reading a chat

- Your lines are on the right, the assistant's answers on the left.
- Each tool call is one row: a dot (filled when it finished, red when it
  failed, hollow when it was refused), the tool, one line on its result,
  and how long it took. Click the row to see its input and result, and
  its undo step.
- A grey line in italics is a note of the chat itself, such as *stopped*;
  a red one is a problem with the assistant.
- Assistants that count tokens show them under the chat (tokens in and
  out of this chat).

## Undo, sessions and privacy

Each call that changes the view or the display is an undo step of its
own, so **Ctrl + Z** takes the assistant's work back one step at a time.
Sending a line, stopping or answering a question are not undo steps.

**File ▸ Save session** keeps the chats in the `.murmel` file (format
1.28, [sessions.md](sessions.md)): what you wrote, the answers and each
call with its input and result. Pictures and keys are never written
there. Loading the session brings the chats back.

The offline assistant sends nothing anywhere, and a local model sends
nothing off your computer. Claude Code, Codex, the Claude API and the
OpenAI API send your lines, the tools' descriptions and results, and (with
*Pictures* on) pictures of the view to their provider. API keys stay in
the system's keychain (see above).

## The chat from the command line and from agents

The chat is a set of tools like any other (`chat.send`, `chat.stop`,
`chat.new`, `chat.select`, `chat.answer`, `chat.list`, `chat.show`,
`chat.models`, `chat.set_key`, `chat.forget_key`, `settings.set_chat`;
[tools.md](tools.md)). `chat.list` says for each service whether it has
a key and where from, never the key itself.

```sh
murmel call chat.send --input '{"text": "view top; fit"}'
```

Without a window nobody can answer a question, so a call that would ask
is refused with a note that names the kind to allow in
`murmel-agents.toml`.

## Settings

`[chat]` in `settings.toml`:

```toml
[chat]
provider = "commands"   # commands, claude-code, local, anthropic, openai, codex
pictures = true         # send pictures of the view to the assistant
models = { claude-code = "sonnet", local = "qwen3", anthropic = "claude-opus-5-5" }
local_url = ""          # your own local server, up to /v1
cost_cap_usd = 0.0      # the most one chat may cost with an API key; 0: no cap
```

No key is ever kept here; see
[the Claude API and the OpenAI API](#the-claude-api-and-the-openai-api-with-your-key).

`settings.set_chat` changes them (`model` for the assistant chosen), as
do the panel's *Assistant* and *Model* lists and *Pictures* switch;
`chat.models` lists the models to choose from.

## Troubleshooting

| You see | Why | What to do |
|---|---|---|
| *refused: … reaches outside the project* | the path is outside the project folder | save the session in the case folder, or move the file there |
| every path refused | no project folder yet | open a mesh or save the session |
| *nobody can answer here* | the line ran from the command line and needed an answer | allow the kind in `murmel-agents.toml`, or use the window |
| `CHAT001` | that assistant is not known or not available | choose another in the panel; for Claude Code see [Claude Code](#claude-code) |
| *Claude Code ended without an answer; is it signed in?* | Claude Code is not signed in, or could not reach Anthropic | run `claude` once in a terminal and sign in |
| *Claude Code ended: …* | Claude Code stopped with that message | the message says why; `claude --version` should work in a terminal |
| *Codex ended without an answer; is it signed in?* | Codex is not signed in, or could not reach OpenAI | run `codex` once in a terminal and sign in with ChatGPT |
| a program's tools are missing | `kofl` or `foehn` was not found, or its server did not start | `chat.list` names the problem under `programs`; install it or set `MURMEL_KOFL` / `MURMEL_FOEHN` |
| *KoflCraft ended: …* (or FoehnCraft) | the program's server stopped | the message says why; the next line starts it again |
| *Codex: …* | Codex reported that problem (a limit of your plan, a model it does not know) | the message says why; `codex --version` should work in a terminal |
| `CHAT002` | the assistant is still answering | wait or press Stop |
| `CHAT005` | `murmel-agents.toml` cannot be read | fix the file or delete it |
| `CHAT006` | no local model server answers, or it has no model | start Ollama or LM Studio's server, download a model, or set `local_url` |
| *… answered 400: … does not support tools* | the local model cannot call tools | choose a model that can (Qwen 3, Llama 3.1 and newer, Mistral) |
| *no API key for anthropic* (or openai) | no key in the keychain or the environment | paste one in the panel's *API key* field, or set the environment variable |
| *the Claude API answered 401* (or the OpenAI API) | the key is wrong or was revoked | *Forget* it and paste a new one |
| *… answered 400: … credit balance is too low* | the account has no credit | add credit in the service's console |
| *… answered 429* | too many requests or tokens per minute | wait a minute; a smaller model has higher limits |
| `CHAT008` | the list of readable folders and files cannot change (no project folder yet, or the path does not exist) | save the session or open a mesh first; name a path that exists |
| `CHAT007` | the keychain cannot keep or give the key (locked, or no Secret Service on Linux) | unlock it, start GNOME Keyring or KWallet, or use the environment variable |
| macOS asks whether *murmelcraft* may use *MurmelCraft* in your keychain | a new build of MurmelCraft reads the key the last build kept (unsigned builds look new to macOS) | enter your login password and choose *Always Allow* |
| *stopped at the cost cap* | the chat cost more than `cost_cap_usd` | start a new chat, or raise the cap |
| *Claude declined to answer this.* | Claude's safety checks stopped the answer | rephrase the request |
