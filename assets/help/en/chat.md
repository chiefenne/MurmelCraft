+++
covers = ["window.chat", "window.chat_window", "chat.*", "settings.set_chat"]
related = ["palette", "undo", "sessions"]
chapter = "getting-started"
+++
The chat takes what you type and lets an assistant do it with MurmelCraft's own tools: `fit the view and colour by quality`. What it did shows as a short list of steps under its answer; what overwrites, closes or takes long asks you first.

<!-- more -->

## Opening the chat

Press **Shift + S**, or choose Window ▸ *Chat*, with or without a mesh open. The panel docks on the right; drag its edge to make it wider. Type a message; Enter starts a new line, and Cmd + Enter (macOS) or Ctrl + Enter sends it, as does *Send*. A long message scrolls inside the message box, which stays where it is. The button at the right of the chat's title moves the chat into a window of its own, for a second screen, and docks it again (also Window ▸ *Chat in a window of its own*). *Stop* ends the answer; a call already running finishes.

## The side panel

*Show chats, folders and programs*, at the left of the chat's title, brings up three bands in the look of the model tree. When the chat is 640 points wide or more they stay beside the conversation.

- *Chats*: the chats of this session; **+** starts a new one.
- *Folders and files*: the project folder and what you added to it.
- *Programs*: MurmelCraft, KoflCraft and FoehnCraft and what each can do now.

*Chat settings* at the foot holds *Send pictures*, *Search the web*, the Python for scripts, the *Text size* of the conversation and the API key.

## Folders and files

The programs read the project folder and write new files only in its `exports/`, `meshes/`, `runs/`, `scripts/` and `cases/`. Click the first row of the band to choose the project folder; until you do, it is the folder of the saved session, or else of the mesh that was open when the chat began.

The assistant writes, changes and reads text files there itself: scripts, FoehnCraft case files, tables. Click such a step for the text and *Copy*. A file that is replaced keeps its earlier version in a folder `earlier` beside it. Hidden files are left alone. The text of a file it reads goes to the assistant's service, so keep text that must not leave outside the project folder.

To let them read more, drop files or folders on the chat, or use the paper clip in the message box, or **+** in the band. A folder counts with everything in it. What you add is read only and is named in your message as a chip. The chat hands the programs only the names; each program reads the file from the disk itself, so a mesh or an STL may be of any size.

## Assistants

Click the assistant chip in the message box to choose who answers and with which model. *Typed commands* works offline and needs no account: each line is a short command of the search (`view top`, `slice z 0.3`, `hide outlet`), several lines or `;` run one after the other.

*Claude Code* understands sentences. It runs on your computer with your own Claude sign-in: install it, run `claude` once in a terminal to sign in, then choose it here. It can use only MurmelCraft's tools, and each of its calls goes through the same rules.

*OpenAI Codex* works the same way with your ChatGPT sign-in: install Codex, run `codex` once in a terminal to sign in, then choose it here. Its own shell and file tools are off; it uses MurmelCraft's tools and, with the globe on, its web search.

With any assistant but *Typed commands* the chat also drives KoflCraft and FoehnCraft when they are installed: their tools appear as `kofl.…` and `foehn.…`, meshes go to `meshes/` and runs to `runs/` of the project, and builds and runs ask first, then go on in the background with a progress bar in their step.

The globe beside the assistant chip lets the assistant search the web and read pages: coloured is on, crossed out is off, dimmed means this assistant has none (*Local model* and *Typed commands*). Each search is a step; click it for its pages as links. The search runs at the assistant's service, so switch it off for a confidential project.

*Local model* talks to Ollama, LM Studio or another compatible server on your computer; nothing leaves it.

*Claude API* and *OpenAI API* need your own API key: choose one, paste the key into the *API key* field above the message box and press *Keep in keychain*. The key goes into the system's keychain (or set `ANTHROPIC_API_KEY` / `OPENAI_API_KEY`, which wins) and is shown only by its last four characters; *Forget* in *Chat settings* takes it out. Beside the chat's title you see the tokens and what they cost; `cost_cap_usd` in the settings stops a chat that costs more. [The user guide](https://github.com/chiefenne/MurmelCraft/blob/main/docs/chat.md) has the details.

## Ratsch, the chat on its own

`ratsch`, beside `murmelcraft` and `murmel`, is the same chat in a window of its own for all three programs. It drives this window while it is open (each change is an undo step here), else MurmelCraft runs headless for it, and KoflCraft and FoehnCraft as above. Its project folder is chosen the same way; the same rules, folders, `murmel-agents.toml` and keychain keys count in both.

## What runs and what asks

- **Look**: views, colours, slices, reading files in the project folder and in the folders you added. Runs.
- **Write**: a new file in one of the five folders of the project the chat writes in, or a text file changed there with its earlier version kept. Runs.
- **Overwrite or close**: replacing a file, closing the mesh, loading a session, changing settings. Asks.
- **Long job**: a movie, a blocked copy, a mesh build, a solver run. Asks.
- **Python**: a script, or installing packages. Asks, with the script on the card.
- **Outside your folders**: reading asks, with *Allow once*, *Add its folder for good* and *Refuse*; writing is always refused.

A question shows as a card pinned above the message box: *Allow once* (Enter), *Always allow* (this kind of call from now on, kept in `murmel-agents.toml` in the project folder) or *Refuse* (Esc).

## Python scripts

The assistant can write a Python script into `scripts/` and run it with your own Python. A card shows the script first: *Run once*, *Allow scripts in this chat* (the later ones of this chat run without a card) or *Refuse*. *Stop* ends a script; its step shows what it prints.

On macOS, and on Linux with Bubblewrap, the system fences the script in: it reads the project and the folders you added, writes only in the project's five folders, and has no network and none of your environment variables. On Windows there is no fence: the card says so, and every script asks.

*Chat settings* names the Python: automatic is the project's `.venv`, else the first one found. When a package is missing the assistant can offer to install it; that asks every time and shows the command.

Ask for the *starters*: a pipe with fins from a few numbers, its FoehnCraft case with water, metal and air, and the fin efficiency of a result as a 3D field.

## Long runs in the background

A mesh build, a solver run or a script that takes longer than 20 seconds goes on in the background. A row above the message box shows it with its progress; the cross at its end ends it. You can keep writing. When it ends, the assistant is told and goes on by itself. Closing the window ends the jobs.

## Steps, undo and sessions

The calls of one answer are gathered in a box of steps, each in plain words with the program's logo; click the box's head to fold it and a step to see its input and result. Each call that changes the view is an undo step of its own, so Ctrl + Z takes the assistant's steps back one by one. The chats are kept in the session file; keys and pictures never are.
