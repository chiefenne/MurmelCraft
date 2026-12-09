+++
covers = ["window.chat", "chat.*", "settings.set_chat"]
related = ["palette", "undo", "sessions"]
chapter = "getting-started"
+++
The chat takes what you type and lets an assistant do it with MurmelCraft's own tools: `fit the view and colour by quality`. Each call shows as one short row; what overwrites, closes or takes long asks you first.

<!-- more -->

## Opening the chat

Press **Shift + S**, or choose Window ▸ *Chat*. The panel docks on the right. Type a line and press Enter; Shift + Enter starts a new line. *Stop* ends the answer; a call already running finishes.

## Assistants

Choose the assistant at the top of the panel. *Typed commands* works offline and needs no account: each line is a short command of the search (`view top`, `slice z 0.3`, `hide outlet`), several lines or `;` run one after the other.

*Claude Code* understands sentences. It runs on your computer with your own Claude sign-in: install it, run `claude` once in a terminal to sign in, then choose it here. It can use only MurmelCraft's tools, and each of its calls goes through the same rules.

*OpenAI Codex* works the same way with your ChatGPT sign-in: install Codex, run `codex` once in a terminal to sign in, then choose it here. Its own shell and tools are off; it uses only MurmelCraft's tools.

With any assistant but *Typed commands* the chat also drives KoflCraft and FoehnCraft when they are installed: their tools appear as `kofl.…` and `foehn.…`, meshes go to `meshes/` and runs to `runs/` of the project, and builds and runs ask first, then go on in the background with their progress in the row.

*Local model* talks to Ollama, LM Studio or another compatible server on your computer; nothing leaves it.

*Claude API* and *OpenAI API* need your own API key: choose one, paste the key into the *API key* field and press *Keep in keychain*. The key goes into the system's keychain (or set `ANTHROPIC_API_KEY` / `OPENAI_API_KEY`, which wins) and is shown only by its last four characters. Below the chat you see the tokens and what they cost; `cost_cap_usd` in the settings stops a chat that costs more. [The user guide](https://github.com/chiefenne/MurmelCraft/blob/main/docs/chat.md) has the details, and the assistants that follow.

## Ratsch, the chat on its own

`ratsch`, beside `murmelcraft` and `murmel`, is the same chat in a small window with the logos of all three programs. It drives this window while it is open (each change is an undo step here), else MurmelCraft runs headless for it, and KoflCraft and FoehnCraft as above. Choose its project folder at the top; the same rules, `murmel-agents.toml` and keychain keys count in both.

## What runs and what asks

- **Look**: views, colours, slices, reading files in the project folder. Runs.
- **Write**: a new file in `exports/`, `meshes/` or `runs/` beside the session. Runs.
- **Overwrite or close**: replacing a file, closing the mesh, loading a session, changing settings. Asks.
- **Long job**: a movie, a blocked copy, a FoehnCraft post run. Asks.
- **Outside the project**: always refused.

A question shows as a card: *Allow once* (Enter), *Always allow* (this kind of call from now on, kept in `murmel-agents.toml` beside the session) or *Refuse* (Esc). The project folder is the folder of the saved session, or else of the open mesh.

## Rows, undo and sessions

Click a call's row to see its input and result. Each call that changes the view is an undo step of its own, so Ctrl + Z takes the assistant's steps back one by one. The chats are kept in the session file; keys and pictures never are.
