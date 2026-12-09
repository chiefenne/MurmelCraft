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

Choose the assistant at the top of the panel. *Typed commands* works offline and needs no account: each line is a short command of the search (`view top`, `slice z 0.3`, `hide outlet`), several lines or `;` run one after the other. Assistants that understand sentences come in the next versions; [the user guide](https://github.com/chiefenne/MurmelCraft/blob/main/docs/chat.md) says which and how to set them up.

## What runs and what asks

- **Look**: views, colours, slices, reading files in the project folder. Runs.
- **Write**: a new file in `exports/`, `meshes/` or `runs/` beside the session. Runs.
- **Overwrite or close**: replacing a file, closing the mesh, loading a session, changing settings. Asks.
- **Long job**: a movie, a blocked copy, a FoehnCraft post run. Asks.
- **Outside the project**: always refused.

A question shows as a card: *Allow once* (Enter), *Always allow* (this kind of call from now on, kept in `murmel-agents.toml` beside the session) or *Refuse* (Esc). The project folder is the folder of the saved session, or else of the open mesh.

## Rows, undo and sessions

Click a call's row to see its input and result. Each call that changes the view is an undo step of its own, so Ctrl + Z takes the assistant's steps back one by one. The chats are kept in the session file; keys and pictures never are.
