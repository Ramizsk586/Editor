# Slash Commands

## What changed

`src/app/agent.rs` — added `/new`, `/clear`, `/compress`, `/help` to the slash-command popup and implemented their handlers:
- `/new` / `/clear`: clears chat history, starts a fresh chat.
- `/compress`: runs `compact_conversation()` to summarize older messages and start a new chat with context.
- `/help`: posts a list of available commands into the chat.
- `/model` and `/agent` continue to open their selection popups.

Popup width increased from 90% of the input box (5% margin each side) to 98.5% (0.75% margin each side), so it is only 1.5% narrower than the input box.

## Files

- `src/app/agent.rs` — slash popup, `send_now` handler, popup width.
