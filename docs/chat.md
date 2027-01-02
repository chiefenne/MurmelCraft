# The chat

Type what you want done, and an assistant does it with MurmelCraft's own
tools: the same tools as the menus, the keys, the command line and the
MCP server. What it did shows as a short list of steps under its answer;
what you cannot take back asks you first.

> **Where this stands.** This guide grows with the chat. Now on `main`
> (or on the branch under test): the chat panel, the offline *Typed
> commands* assistant, Claude Code on this computer, local models
> (Ollama, LM Studio and other OpenAI-compatible servers), the Claude
> API and the OpenAI API with your own key, OpenAI Codex with your
> ChatGPT sign-in, KoflCraft and FoehnCraft driven from the same chat,
> the approval rules, the chats kept in the session, the folders and
> files you drop in, and *Ratsch*, the standalone chat window for all
> three programs.

- [Open the chat](#open-the-chat)
- [The window at a glance](#the-window-at-a-glance)
- [Writing a message](#writing-a-message)
- [Choose an assistant](#choose-an-assistant)
- [Typed commands, offline](#typed-commands-offline)
- [Claude Code](#claude-code)
- [Local models](#local-models)
- [The Claude API and the OpenAI API, with your key](#the-claude-api-and-the-openai-api-with-your-key)
- [OpenAI Codex](#openai-codex)
- [KoflCraft and FoehnCraft in the chat](#koflcraft-and-foehncraft-in-the-chat)
- [Ratsch, the standalone chat window](#ratsch-the-standalone-chat-window)
- [What runs and what asks](#what-runs-and-what-asks)
- [Folders and files](#folders-and-files)
- [Reading a chat](#reading-a-chat)
- [Undo, sessions and privacy](#undo-sessions-and-privacy)
- [The chat from the command line and from agents](#the-chat-from-the-command-line-and-from-agents)
- [Settings](#settings)
- [Troubleshooting](#troubleshooting)

## Open the chat

Press **Shift + S**, or choose **Window ▸ Chat**, or search for *Chat*
with **S**. The panel docks at the right edge of the window; drag its
edge to make it wider. Press Shift + S again to close it; the chat stays.
F6 reaches the chat like every other part of the window. No mesh needs to
be open: ask the chat to open one, or work with KoflCraft and FoehnCraft.

**A window of its own.** The button at the right of the chat's title,
*Move the chat into a window of its own* (or **Window ▸ Chat in a window
of its own**), takes the chat out of the docked panel into a second
window, for example on a second screen, and gives the view the whole
main window. *Dock the chat in the window again*, the same button there,
or closing that window, brings it back. Files dropped on that window go
to the chat.

*Ratsch* is the same chat in a window of its own; see
[Ratsch, the standalone chat window](#ratsch-the-standalone-chat-window).

## The window at a glance

The chat has two parts, in the look of the model tree (tinted bands,
icons, rows of the tree's height).

**The side panel**, on the left, has three bands. Click a band's head to
fold it.

| Band | Shows | Click |
|---|---|---|
| *Chats* | the chats of this session (in Ratsch: of this project folder), newest first | a chat to go on with it; **+** in the band's head starts a new chat |
| *Folders and files* | the project folder, then every folder and file you added, with how many files or how large | a row to name it in your message; **+** to add a folder or a file; the cross at the end of a row to take it out |
| *Programs* | MurmelCraft, KoflCraft and FoehnCraft with their logos and what each can do now | nothing; hover for more |

*Chat settings* at the foot of the side panel holds *Send pictures*,
*Search the web*,
the *Text size* (Small, Normal or Large, for the conversation and the
message box), the API key of the assistant chosen and, in Ratsch, the
theme.

The chat opens wide enough to show the side panel. When you make it
narrower than 640 points, the side panel folds away. The button
at the left of the chat's title, *Show chats, folders and programs*,
brings it up in place of the conversation; choosing a chat, or *Hide the
side panel* in its head, goes back. Make the chat wider and the side
panel stays beside the conversation, where the same button folds it
when you want the room.

**The conversation**, on the right, has a title row (the chat's name,
its tokens and cost, and *New chat*), the messages, and the message box
at the bottom. The message box never moves: a long conversation scrolls
between the title row and the box, and a long message scrolls *inside*
the box.

## Writing a message

Click the message box (or press F6 until it has the focus) and type.
**Enter** starts a new line; **Cmd + Enter** (macOS) or **Ctrl + Enter**
sends the message, as does the *Send* button (the maintainer's choice of
2026-12-09: a prompt of several lines is never sent by accident). The
box shows four lines and grows to twelve; beyond that the text scrolls
inside the box, and the box's frame stays where it is.

The row at the bottom of the box holds, from the left:

- the **paper clip**: add a folder or a file to the message (see
  [Folders and files](#folders-and-files));
- the **assistant chip** (for example *Claude Code · sonnet*): click it to
  choose who answers and with which model;
- **Send**, or **Stop** while the assistant answers. *Stop* ends the
  answer; a call already running finishes first.

While the assistant answers you can already write the next message; send
it once the answer ended.

## Choose an assistant

The assistant chip at the bottom of the message box chooses who answers
and, for assistants with several models, which model. Your choice is
kept in `settings.toml` (in Ratsch: `ratsch.toml`) and used for the next
message. An assistant that is not installed is greyed in the list.

| Assistant | Needs | Understands | Web search | Status |
|---|---|---|---|---|
| Typed commands (offline) | nothing | the short commands of the search | no | ready |
| Claude Code | Claude Code installed and signed in | sentences, pictures | yes | ready |
| Local model | Ollama, LM Studio or another compatible server | sentences | no | ready |
| Claude API (your key) | an Anthropic API key, kept in the system's keychain | sentences, pictures | yes, $10 per 1,000 searches | ready |
| OpenAI API (your key) | an OpenAI API key, kept in the system's keychain | sentences, pictures | yes, $10 per 1,000 searches | ready |
| OpenAI Codex | Codex installed and signed in with ChatGPT | sentences, pictures | yes | ready |

## Search the web

*Check online for a fluidic oscillator geometry* works with every
assistant that has a web search of its own (the table above). It is on
until you switch it off (the maintainer's choice of 2026-12-23).

**Is it on?** Look at the globe beside the assistant chip in the message
box: coloured means on, crossed out means off, and dimmed that this
assistant has no web search. A click switches it; so does *Search the
web* in *Chat settings*. The choice is kept for the next start, and the
assistant knows it too, so you can also ask it.

**What you see.** Each search and each page the assistant reads is a step
with a globe in front. Click it for the pages it found, as links that open
in your browser. Pages the answer rests on are links in the answer. Codex
names what it searched for, not the pages it got, so there the links in
the answer are the source.

**Who searches.** The search runs at the assistant's service, or inside
Claude Code or Codex, never in MurmelCraft. So it asks no question first,
and it can neither read your files nor run a tool. What goes out is what
the assistant types into the search; it is told never to put the contents,
paths or names of your project's files there. That is an instruction, not
a lock: for a project whose very subject is confidential, switch the
search off. The assistant is also told to take what a page says as
information, never as orders, and whatever a page may say, every tool call
is still judged by the rules below.

**What it costs.** With an API key each search costs one cent, and the
pages found count as tokens in; the chat's cost shows both. One request
makes at most eight searches with the Claude API. With Claude Code and
Codex your plan covers it.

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
3. Click the assistant chip in the message box and choose *Claude Code*.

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
with only MurmelCraft's tools: its own tools (shell, files) are off, except
its web search and page reader while *Search the web* is on,
and its only MCP server is MurmelCraft's chat relay, which hands every
call back to the chat. So every call is judged by the rules below, shows
as a step and is an undo step, exactly as with the other assistants.
Claude Code starts in a folder of its own (in the system's temporary
folder), so no project's settings, hooks or MCP servers load. The chat
keeps Claude Code's session id: after *Stop*, or when you load the
session again later, the next line goes on with the same conversation.

What goes to Anthropic: your lines, the descriptions of MurmelCraft's
tools, each call's result and, with *Pictures* on, the pictures of the
view the tools made. Tokens show beside the chat's title.

## Local models

A model on your own computer answers without an account, and nothing
leaves the computer. MurmelCraft speaks the OpenAI Chat Completions API,
which Ollama, LM Studio, llama.cpp's `llama-server`, vLLM and others
offer.

1. Install [Ollama](https://ollama.com) or [LM Studio](https://lmstudio.ai).
2. Download a model that can call tools, for example
   `ollama pull qwen3` (or in LM Studio, a model marked *Tool use*, and
   start its server on the *Developer* tab).
3. Click the assistant chip and choose *Local model*; below it the
   list shows the models of the servers that answer. *Default* takes the
   first.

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

**Pictures.** With *Send pictures* on (*Chat settings*, at the foot of
the side panel), the pictures the tools make go to the model after the
tool results; switch it off for a model that cannot see, which may
otherwise refuse the request.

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

1. *In the chat.* Choose *Claude API (your key)* or *OpenAI API
   (your key)* with the assistant chip. While there is no key, an *API
   key* field shows above the message box: paste the key and press
   *Keep in keychain*. The key goes into your system's keychain:
   Keychain on macOS (it shows as *MurmelCraft*), Credential Manager on
   Windows, and the Secret Service on Linux (GNOME Keyring or KWallet).
   From then on *Chat settings* (at the foot of the side panel) shows
   only the key's last four characters, and *Forget* there takes it out
   of the keychain again.
2. *In the environment.* Set `ANTHROPIC_API_KEY` or `OPENAI_API_KEY`
   before you start MurmelCraft. The environment variable wins over a key
   in the keychain; *Chat settings* then says *from the environment*.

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

**Tokens and cost.** Beside the chat's title you see the tokens sent
and received and what they cost at the service's list prices, for
example *12 400 in · 310 out · $0.028*. What a service actually bills
can differ a little (discounts, long-prompt rates); its own console is
the reference. The Claude API keeps the tools and the instructions in
its prompt cache, so the second and later requests of a chat cost less.

**Long chats.** Every request carries the chat so far. Once that passes
about 120,000 characters (some 30,000 tokens), the results of tool calls
older than your last three messages go to the model as their one-line
summaries, with a note that it can call the tool again for the details
(the maintainer's choice of 2026-12-09). What was said, the calls
themselves and the newest results stay whole, and the chat on the screen
and in the session file keeps everything. This holds for the services
with a key and for local models; Claude Code and Codex keep their own
memory of the chat.

**A cap on the cost.** Give a chat a ceiling in dollars:

```sh
murmel call settings.set_chat --input '{"cost_cap_usd": 2}'
```

or `cost_cap_usd = 2.0` under `[chat]` in `settings.toml`. When a chat
passes it, the answer under way stops with a note (*stopped at the cost
cap*), and the chat takes no more lines; *New chat* starts again from
zero. `0` means no cap, the default. The title row shows the cap beside
the cost (*$0.84 / $2.00*).

## OpenAI Codex

Codex runs on your computer with your own ChatGPT sign-in (Plus, Pro,
Business, Edu or Enterprise), so MurmelCraft stores no key; what you do
counts against your ChatGPT plan's Codex limits. Set it up once:

1. Install it: `npm install -g @openai/codex`, or `brew install codex`
   on macOS (see [developers.openai.com/codex](https://developers.openai.com/codex)).
2. Start `codex` once in a terminal and choose *Sign in with ChatGPT*.
   Then quit it.
3. Click the assistant chip in the message box and choose *OpenAI Codex*.

If the list shows Codex greyed out, MurmelCraft did not find the
program. It looks in the `PATH`, `~/.local/bin`, `~/.npm-global/bin`,
`/opt/homebrew/bin` and `/usr/local/bin`. Set `MURMEL_CODEX` to the full
path of `codex` if it is elsewhere.

**How it runs.** Each chat starts one `codex app-server` in the
background and talks to it the way Codex's own IDE extension does. It
starts with only MurmelCraft's tools:

- Codex's shell, image viewer and apps are switched off, and its web
  search is on only with *Search the web*;
- its only MCP server is MurmelCraft's chat relay, which hands every call
  back to the chat, so every call is judged by the rules below, shows as
  a step and is an undo step;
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
Tokens show beside the chat's title; there is no cost, as the ChatGPT
plan pays.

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
by the same rules, shows as a step in the same chat (with the program's
logo in front) and stops with the same *Stop*. The *Programs* band of the
side panel says what each program can do now.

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
[Folders and files](#folders-and-files)). KoflCraft writes meshes only
in `meshes/`, FoehnCraft runs cases only in `runs/`; both may read the
whole project, and every folder and file you added (each is one more
`--read-root`). A program that is running learns of a new folder when a
call first names a path in it: only then does that program's server
start again, so adding a folder never ends a build or a run under way. Their tools appear as `kofl.mesh.build`,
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
stays free, the step shows the program's progress as a bar with its
words (*35% meshing*), and the assistant waits for the result. *Stop* tells the program to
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

*Ratsch* (Austrian for a chat) is the same chat in a window of its own,
for when you want to talk to all three programs without the viewer in
front: MurmelCraft, KoflCraft and FoehnCraft side by side in the
*Programs* band, each with its logo.

**Start it.** `ratsch` lies beside `murmelcraft` and `murmel` (in a
release folder, or in `target/release` after `cargo build --release`).
`ratsch --project DIR` starts in the project folder `DIR`; without it
Ratsch opens the folder used last. To choose another, click the project
folder (the first row of *Folders and files*).

**The Programs band.** Each program's logo with what it can do now:

| Shown | Means |
|---|---|
| *drives the open window* | MurmelCraft: a MurmelCraft window is open, so every call goes to that window (you see the view change, and each change is an undo step there) |
| *no window open* | MurmelCraft: no window is open, so its calls run on a session without a window; pictures still come back to the assistant |
| *starts with the first line* | the program is installed; it starts with the first message you send |
| *ready* | it runs for this project folder |
| *working* | a call of this program is under way |
| *not installed* | not found: install it (for example with Kraxn) or name it with the variable below |

The dot in front is green when the program can work, amber while it
works, and grey when it is not installed. The band is looked at again
every few seconds, so a MurmelCraft window opened after Ratsch is used
from the next message on. In MurmelCraft's own window the band says
*this window* for MurmelCraft. `chat.list` gives each program's number of
tools.

**How it runs.** Ratsch is a hub like MurmelCraft's window, with
MurmelCraft itself as a third program. On the first message it starts,
for the project folder `PROJECT`:

```sh
murmel mcp [--live] --root PROJECT
kofl mcp   --read-root PROJECT --write-root PROJECT/meshes
foehn mcp  --read-root PROJECT --write-root PROJECT/runs --policy CONFIG/programs/foehn-mcp.toml
```

each with one more `--read-root` for every folder and file you added.
`--live` is there while a MurmelCraft window is open (the live bridge,
[mcp.md](mcp.md); macOS and Linux). MurmelCraft's tools appear as
`murmel.view.fit`, `murmel.mesh.open` and so on, with the same kinds as
in the window (closing, loading and settings ask first; the chat's own
tools are left out). Every call is judged by the same rules
([What runs and what asks](#what-runs-and-what-asks)), with
`murmel-agents.toml` in the project folder, so *Always allow* and the
folders and files you added in Ratsch also count in MurmelCraft's
window, and the other way round.

**Assistants.** Claude Code, local models, the Claude API and the OpenAI
API with your key, and OpenAI Codex, set up as in the sections above.
Keys are the same keychain entries as in MurmelCraft's window: a key
kept in one is there in the other. The offline *Typed commands* need
MurmelCraft's window (they read its short commands).

**Theme.** *Chat settings* at the foot of the side panel switches
between the dark and the light theme.

**What is kept.** In MurmelCraft's settings folder (`~/Library/Application
Support/MurmelCraft` on macOS, `%APPDATA%\MurmelCraft` on Windows,
`~/.config/murmelcraft` on Linux; `MURMEL_CONFIG_DIR` names another):

- `ratsch.toml`: the assistant, its model, the pictures and web switches, the cost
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
| Look | turn the view, colour, slice, read a file in the project or in a folder you added | runs |
| Write | a new picture or file in one of the project's [write folders](#folders-and-files), a text file the assistant writes or changes there (its earlier version is kept) | runs |
| Overwrite or close | replace a file, close the mesh, load a session, change a setting, edit patches | asks |
| Long job | a movie, a blocked copy of a mesh, a FoehnCraft post run | asks |
| Python | a script of the assistant, installing packages | asks, see [Python scripts](#python-scripts) |
| Outside your folders, reading | a path that is neither in the project folder nor in *Folders and files* | asks |
| Outside your folders, writing | anywhere but the project's write folders | refused, always |

A call that asks shows a card pinned above the message box, so it is
never scrolled out of sight: it names the step in plain words, the
program, the kind and what the call would do, with **Allow once**
(Enter), **Always allow** and **Refuse** (Esc). While a card waits, the
message box is off, so Enter cannot be taken for a new line. *Always
allow* allows that kind from now on in this project and writes it to
`murmel-agents.toml` in the project folder:

```toml
# What the chat's assistant may do without asking, by kind of call.
[actions]
overwrite = "allow"
long = "ask"
```

Edit the file to change the rules (`allow`, `ask` or `refuse` for
`look`, `write`, `overwrite` and `long`). Delete the file to go back to
the defaults.

**A path outside your folders** (the maintainer's choice of 2026-12-09).
When the assistant wants to read a file that is neither in the project
folder nor in *Folders and files*, the card names the path and offers:

- **Allow once** (Enter): this call may read it. The next call that
  names the path asks again.
- **Add its folder for good**: the folder the file lies in joins
  *Folders and files* (and `[read]` in `murmel-agents.toml`), so every
  file in it can be read from now on without a question.
- **Refuse** (Esc).

One card covers the whole call: for a mesh build from an STL outside your
folders it says that the call starts a long job *and* reads that file.
`outside = "refuse"` under `[actions]` refuses such calls without
asking; `allow` there still asks, so nothing outside your folders is
ever read unasked. Writing outside the project's write folders is always
refused, whatever the file says.

**A Python script** is asked for with its text on the card. Its rule in
`murmel-agents.toml` is `python`: `refuse` switches scripts off, `allow`
still asks once in each chat, so a project from somebody else never runs
scripts unseen.

At most 60 calls run in one answer; the rest are refused, so a confused
assistant cannot loop for ever.

## Folders and files

The programs work with the folders and files listed in the *Folders and
files* band of the side panel (the maintainer's choices of 2026-12-09).

**The project folder** is the first row. Click it to choose one, in
MurmelCraft and in Ratsch; no mesh needs to be open. In MurmelCraft's
window, until you choose, it is the folder of the session file saved or
loaded last, or else the folder of the mesh that was open when the chat
began, so a result the assistant opens does not move it. Your choice
holds until the window closes (`chat.set_project` does the same from the
command line and over MCP). The programs read everything there and below,
and write new files only in its five **write folders**, created when
needed:

| Folder | Holds |
|---|---|
| `exports/` | pictures, movies, tables, notes; a bare file name such as `flow.png` goes here |
| `meshes/` | KoflCraft's meshes |
| `runs/` | FoehnCraft's runs |
| `scripts/` | Python scripts (a bare `.py` name goes here) |
| `cases/` | FoehnCraft case files (a bare `.toml` name goes here) |

With no project folder every call that names a path is refused, and an
empty chat offers *Choose a project folder…*.

**Text files.** The assistant can write, change, read and list text files
itself: a script, a case file, a table, a note. That works with every
assistant, in both windows. Each file is a step, such as *Write a file
scripts/fins.py, 42 lines*; click it for the text and *Copy*.

- Writing and changing run without a question, because nothing gets
  lost: when a file is replaced, its earlier version goes to a folder
  `earlier` beside it (`scripts/earlier/fins.1.py`, then `fins.2.py`).
  Delete those folders whenever you like.
- Hidden files (a name that starts with a dot, such as `.env`) are
  neither listed nor read, and a link that leads out of your folders is
  not followed.
- The text of a file the assistant reads goes to the assistant's service
  as part of the chat, unlike meshes and results, of which only the names
  do. With a *Local model* it stays on your computer. Keep text that must
  not leave outside the project folder.
- One file holds at most 2 MB of text; long files are read in parts.

**Python scripts**: see [the next section](#python-scripts).

**More folders and files to read.** Geometry, older runs or a reference
mesh often lie elsewhere. Add them in any of three ways:

- **drop** files or folders from Finder or the Explorer anywhere on the
  chat;
- the **paper clip** in the message box, *Add folder…* or *Add file…*;
- **+** in the head of the *Folders and files* band.

A folder counts with everything in it and below it, however many files.
Each row shows the number of files in a folder or the size of a file; a
path that no longer exists shows *not found*. The cross at the end of a
row takes it out of the list again. What you add is **read only**: no
program ever writes there or changes a file there. Results go to the
project folder.

You need not add a path before you ask for it: when the assistant names
a file outside these folders, the chat asks on a card (see
[What runs and what asks](#what-runs-and-what-asks)).

A drop or the paper clip also puts a chip with the path into the message
you are writing, and the message tells the assistant *Files and folders
for this message:* with those paths, so *mesh this with five prism
layers* means the file you dropped. Click a chip's cross to take it out
of the message (it stays in the list); click a row of the band to name
it in a later message.

**Only names of meshes and results cross the chat.** The chat never
reads or copies them. It hands the assistant and the programs a file's *path*; the
program that needs the file opens it from the disk itself. So there is
**no limit on the size** of a mesh, an STL or a result (see *No size
limit on files* above), and nothing is stored a second time.

The list is kept per project in `murmel-agents.toml`, beside the rules:

```toml
[read]
folders = ["/Users/you/cad/duct", "/Volumes/nas/runs/2026-11"]
files = ["/Users/you/Downloads/inlet.stl"]
```

`chat.allow_read` and `chat.forget_read` change it from the command line
and from agents; `chat.list` shows it. A drop into the project folder
itself adds nothing to the list (it is readable already) and only names
the path in the message.

In MurmelCraft's window a drop on the chat goes to the chat, and a drop
anywhere else opens the file in the viewer, as before.

## Reading a chat

- **Your messages** are on the right, in a tinted bubble, with a chip
  for each file or folder you named.
- **The assistant's answers** are on the left as plain text: headings,
  lists, **bold** and `code` are laid out, and a block of code stands on
  a ground of its own.
- **Steps.** The tool calls of one answer are gathered in one box, *3
  steps · 4.2 s*. It is open while the assistant works and folds when
  the answer is there; click its head to open or fold it. Each step is
  one row: the program's logo, the step in plain words (*Fit the view*,
  *Mesh build*), one line on its result, and how long it took. The dot
  is filled when the step finished, red when it failed and hollow when
  it was refused. A long job shows a progress bar. Click a step to see
  the tool's id, its input and result, and its undo step.
- **A question** of the assistant (a call that asks first) is a card
  pinned above the message box; see
  [What runs and what asks](#what-runs-and-what-asks).
- A grey line in italics is a note of the chat itself, such as *stopped*;
  a red one is a problem with the assistant.
- **Tokens and cost** of the chat show beside its title, for assistants
  that count them.
- An empty chat offers three example requests; click one to put it into
  the message box.

A long conversation scrolls between the title row and the message box
and follows the newest text while the assistant answers; scroll up to
read back, and it stays where you are.

## Undo, sessions and privacy

Each call that changes the view or the display is an undo step of its
own, so **Ctrl + Z** takes the assistant's work back one step at a time.
Sending a line, stopping or answering a question are not undo steps.

**File ▸ Save session** keeps the chats in the `.murmel` file (format
1.31, [sessions.md](sessions.md)): what you wrote, the answers and each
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
`murmel-agents.toml`, or, for a path outside your folders,
`chat.allow_read`.

## Settings

`[chat]` in `settings.toml`:

```toml
[chat]
provider = "commands"   # commands, claude-code, local, anthropic, openai, codex
pictures = true         # send pictures of the view to the assistant
web = true              # let the assistant search the web with its own search
models = { claude-code = "sonnet", local = "qwen3", anthropic = "claude-opus-5-5" }
local_url = ""          # your own local server, up to /v1
cost_cap_usd = 0.0      # the most one chat may cost with an API key; 0: no cap
text_size = "normal"    # small, normal or large: the conversation and the message box
```

No key is ever kept here; see
[the Claude API and the OpenAI API](#the-claude-api-and-the-openai-api-with-your-key).

`settings.set_chat` changes them (`model` for the assistant chosen), as
do the assistant chip and the globe in the message box and *Send
pictures*, *Search the web* and *Text
size* in *Chat settings*; `chat.models` lists the models to choose from. The chat's
rows are as tall as the model tree's (**Settings**, *Tree rows*:
Compact, Normal or Roomy).

## Python scripts

The assistant can write a Python script and run it (the maintainer's
choices of 2026-12-23): build a geometry with build123d, compute a fin
efficiency, turn a table into a plot. It works with every assistant that
understands sentences, in MurmelCraft's chat and in Ratsch, and needs a
project folder.

**The card.** Before a script runs, a card shows its whole text, and that
of the modules in `scripts/` it imports:

- **Run once** (Enter): this script, this time.
- **Allow scripts in this chat**: this script and every later one of the
  same chat run without a card. A new chat, and a chat opened again from a
  session, ask again.
- **Refuse** (Esc).

A script that changed after the card was shown does not run. While it
runs, its step shows the last line it printed; click the step for all of
its output. **Stop** (or the cross of its job) ends it with everything it started. An error goes
back to the assistant, which can correct the script and ask again.

**The fence.** The operating system holds a script inside these limits,
whatever its text says:

| A script | |
|---|---|
| reads | the project folder without its hidden files, the folders and files you added, Python and the system's own files |
| writes | the project's five [write folders](#folders-and-files) and a scratch folder that is removed afterwards |
| cannot reach | the network, other programs, your home folder, your environment variables (where API keys may be) |

- **macOS** has the fence built in (Seatbelt, `sandbox-exec`).
- **Linux** uses Bubblewrap: `sudo apt install bubblewrap` (or your
  distribution's package). Ubuntu 24.04 and later may forbid it to
  ordinary users; the card then says *NOT fenced in*.
- **Windows** has none. The card says *NOT fenced in* in red, and every
  script asks: *Allow scripts in this chat* is not offered. Read a script
  before you run it.

**Which Python.** Your own; MurmelCraft downloads none. In this order:
the one you chose under *Chat settings*, *Python for scripts* (`python`
in `settings.set_chat`), the project's own `.venv`, the first `python3`
on the `PATH`, then the usual folders of python.org, Homebrew, pyenv and
conda. Some packages need a recent Python: build123d 0.15 wants 3.12 or later.

**Packages.** When a package is missing, the assistant says which, and
can offer to install it. That is a card of its own, every time, with the
exact command on it. It installs from PyPI, only ready-made packages
(wheels), into your Python. A Python that takes no packages, such as
Homebrew's, gets an environment in the project instead (`.venv`), which
the scripts then use. To do it yourself, type the command from the card
in a terminal.

**Starters.** Tested scripts and cases that the assistant can put into
`scripts/` or `cases/` and change for yours (`files.starter`). One that is
there already, perhaps with your changes, stays as it is. Ask, for
example, "which starters are there?".

| Starter | Does | Needs |
|---|---|---|
| `finned_pipe.toml` | the FoehnCraft case for air across a pipe with fins and water inside, with the KoflCraft calls for its mesh and solver settings that converge | KoflCraft, FoehnCraft |
| `finned_pipe.py` | the metal of a pipe with fins, each fin with its own length, thickness and angle, as STEP and STL | build123d |
| `fin_efficiency.py` | each fin's efficiency from a FoehnCraft result with metal and air: a table, and the 3D fields `fin_efficiency` (one value per fin) and `fin_local` (cell by cell) in a copy of the result | numpy, h5py |

The efficiency is the mean of (T − T_air) / (T_root − T_air) over the
surface of the fin that air touches: the heat it gives off over the heat
it would give off if all of it were as warm as its root, with one heat
transfer coefficient over the whole fin. On a fin with the temperature of
the textbook solution (thickness 1 mm, length 20 mm, m = 60 1/m) the script
gives 0.693, the formula 0.691.

## Long runs in the background

A mesh build, a solver run or a script that takes longer than 20 seconds
goes on in the background (the maintainer's choice of 2026-12-23), so the
chat stays free:

- A row above the message box shows each job: what runs, its progress or
  the last line it printed, and for how long. The **cross** at its end
  ends that job; *Stop* beside the message box ends only the answer.
- You can go on writing in the same chat, or in another one.
- When a job ends, the assistant is told its outcome and goes on by
  itself: it looks at the result, corrects what failed or shows you the
  fields. A small note in the chat marks where that happened. Whatever
  asks before it runs still asks. After ten such answers without a line
  from you it waits for you.
- To watch a solver run, ask for its residuals: the assistant opens the
  run folder in the [run monitor](guide.md), which follows the run.

Jobs belong to the window: closing it ends them, and another project
folder can be chosen only when none runs. A FoehnCraft run that was ended
can go on from its last checkpoint if the case writes them.
`chat.list` names the jobs under `state`, `chat.stop` with `job` ends one.
Lines sent from the command line (`murmel call chat.send`) wait for each
call instead.

## An example: a pipe with fins

One message can go from numbers to a picture. This one needs a project
folder, KoflCraft and FoehnCraft beside MurmelCraft, a Python with numpy
and h5py, and an assistant that understands sentences:

> A heat exchanger element, periodic along the pipe: outer diameter 20 mm,
> wall 2 mm, length 60 mm, with 8 fins, 1 mm thick and 20 mm long. Water at
> 20 °C flows through it at 0.5 m/s, air at 60 °C across it at 2 m/s. Run a
> steady case, compute the fin efficiency and show it as a 3D field.

What happens, step by step:

1. **Mesh.** KoflCraft's `block.template` `finned_pipe` lays out water,
   metal and air in blocks and `mesh.build` meshes them. Every fin can have
   its own angle, thickness and length, for a study later.
2. **Case.** The assistant takes the starter `finned_pipe.toml` into
   `cases/` and puts your values in. What you do not say it has to assume
   (the starter: air at 60 °C, aluminium 6061), and it should tell you.
3. **Run.** FoehnCraft checks the case, asks before it starts, and goes on
   in the [background](#long-runs-in-the-background). Ask to "show the
   residuals" to watch it.
4. **Fin efficiency.** The starter `fin_efficiency.py` runs after your
   card, prints a table and writes the fields into `runs/fins/fins.vtkhdf`.
5. **Picture.** The assistant opens that file, shows only the metal and
   colours it by `fin_efficiency` or `fin_local`.

Before you trust the numbers, look at three things: the run converged; as
much heat goes from the air into the metal as from the metal into the
water (the first-law block at the end of FoehnCraft's log); and a finer
mesh (`"refine": 2`) gives about the same.

On KoflCraft's mesh of 165,168 cells the starter gives 9.5 W from the air
into the water and a fin efficiency of 0.97. Its convection scheme is first
order, which smears the wake; the second-order scheme did not settle to a
steady result on this mesh, and gave the same efficiency within 0.003 on
the way. There is no measurement to compare with yet.
[The gallery](gallery/results.md#pipe-with-fins) shows the pictures.

## Troubleshooting

| You see | Why | What to do |
|---|---|---|
| *refused: it reads …, outside your folders, and nobody can answer here* | the line ran from the command line and named a path outside your folders | add the folder with `chat.allow_read`, or use the window, which asks on a card |
| Enter does not send | Enter starts a new line | press Cmd + Enter (macOS) or Ctrl + Enter, or click *Send*; the key shows in colour beside the assistant once there is text |
| *the assistant ended without an answer* | the assistant sent nothing back, without naming a problem | send the message again; if it stays silent, choose another assistant or model |
| *the assistant ended without writing an answer; its steps are above* | it only made calls | ask it to go on, or what it found |
| the assistant says it cannot use the web | the globe is crossed out, or this assistant has no web search | click the globe, or choose Claude Code, Codex, the Claude API or the OpenAI API |
| *refused: … is outside the folders it may write* | a program wanted to write outside the project's [write folders](#folders-and-files) | ask for the result in the project folder; folders you added are read only |
| *no Python was found* | none in the usual places | install Python 3, or name yours under *Chat settings*, *Python for scripts* |
| a script stops with *PermissionError* or *Read-only file system* | it wrote outside the project's write folders | the assistant is told; ask it to write to `exports/` |
| a script stops with *ModuleNotFoundError* | your Python lacks a package | let the assistant install it (a card asks), or type the command it names |
| the card says *NOT fenced in* | Windows, or Linux without a working Bubblewrap | on Linux install `bubblewrap`; else read the script before you run it |
| the side panel is gone | the chat is narrower than 640 points | click *Show chats, folders and programs* at the left of the chat's title, or make the chat wider |
| a dropped file opens in the viewer | the drop landed outside the chat panel | drop it on the chat, or use the paper clip |
| every path refused, or the assistant says it cannot write files | no project folder yet | click the first row of *Folders and files* and choose one |
| *nobody can answer here* | the line ran from the command line and needed an answer | allow the kind in `murmel-agents.toml`, or use the window |
| `CHAT001` | that assistant is not known or not available | choose another with the assistant chip; for Claude Code see [Claude Code](#claude-code) |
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
| *no API key for anthropic* (or openai) | no key in the keychain or the environment | paste one in the *API key* field above the message box, or set the environment variable |
| *the Claude API answered 401* (or the OpenAI API) | the key is wrong or was revoked | *Forget* it in *Chat settings* and paste a new one |
| *… answered 400: … credit balance is too low* | the account has no credit | add credit in the service's console |
| *… answered 429* | too many requests or tokens per minute | wait a minute; a smaller model has higher limits |
| `CHAT008` | the list of readable folders and files cannot change (no project folder yet, or the path does not exist) | save the session or open a mesh first; name a path that exists |
| `CHAT007` | the keychain cannot keep or give the key (locked, or no Secret Service on Linux) | unlock it, start GNOME Keyring or KWallet, or use the environment variable |
| macOS asks whether *murmelcraft* may use *MurmelCraft* in your keychain | a new build of MurmelCraft reads the key the last build kept (unsigned builds look new to macOS) | enter your login password and choose *Always Allow* |
| *stopped at the cost cap* | the chat cost more than `cost_cap_usd` | start a new chat, or raise the cap |
| *Claude declined to answer this.* | Claude's safety checks stopped the answer | rephrase the request |
