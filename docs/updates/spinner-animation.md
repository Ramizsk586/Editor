# Tool-Calling Spinner Animation

## What changed

`src/app/agent.rs` — `draw_spinner` now renders as a 24-segment arc with a fading tail (alpha gradient from 1.0 to 0.15) and a slightly thicker stroke (1.8px), spinning faster (6.0 rad/s). Gives a smoother, more polished loading indicator during agent tool calls and LLM streaming.

## Files

- `src/app/agent.rs` — `draw_spinner`.
