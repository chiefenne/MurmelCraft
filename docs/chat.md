# The chat

Type what you want done, and an assistant does it with MurmelCraft's own
tools: the same tools as the menus, the keys, the command line and the
MCP server. Each call shows as one short row in the chat; what you cannot
take back asks you first.

> **Where this stands.** This guide grows with the chat. Now on `main`
> (or on the branch under test): the chat panel, the offline *Typed
> commands* assistant, Claude Code on this computer, local models
> (Ollama, LM Studio and other OpenAI-compatible servers), the approval
> rules and the chats kept in the session. Coming next, in this order
> (the maintainer's choice of 2026-12-09): API keys for Claude and
> OpenAI, OpenAI Codex, then KoflCraft and FoehnCraft driven from the
> same chat, and a small standalone chat window beside Kraxn.

- [Open the chat](#open-the-chat)
- [Choose an assistant](#choose-an-assistant)
- [Typed commands, offline](#typed-commands-offline)
- [Claude Code](#claude-code)
- [Local models](#local-models)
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
| Claude or OpenAI with an API key | a key, kept in the system's keychain | sentences, pictures | later stage |
| OpenAI Codex | Codex installed and signed in | sentences | later stage |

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

The offline assistant sends nothing anywhere. Claude Code and the
assistants of the next stages send your lines, the tools' descriptions
and results, and (with *Pictures* on) pictures of the view to their
provider.

## The chat from the command line and from agents

The chat is a set of tools like any other (`chat.send`, `chat.stop`,
`chat.new`, `chat.select`, `chat.answer`, `chat.list`, `chat.show`,
`settings.set_chat`; [tools.md](tools.md)):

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
provider = "commands"   # the assistant new lines go to: commands, claude-code, local
pictures = true         # send pictures of the view to the assistant
models = { claude-code = "sonnet", local = "qwen3" }   # a model per assistant
local_url = ""          # your own local server, up to /v1
```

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
| `CHAT002` | the assistant is still answering | wait or press Stop |
| `CHAT005` | `murmel-agents.toml` cannot be read | fix the file or delete it |
| `CHAT006` | no local model server answers, or it has no model | start Ollama or LM Studio's server, download a model, or set `local_url` |
| *… answered 400: … does not support tools* | the local model cannot call tools | choose a model that can (Qwen 3, Llama 3.1 and newer, Mistral) |
