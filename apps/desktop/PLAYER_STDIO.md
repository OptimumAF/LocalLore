# Native player transport

The Windows executable accepts `--player-stdio <absolute profile directory>` as an alternative entry point. Start it as a child process with redirected stdin, stdout and stderr. The process opens the same workspace, player preferences, model manager, creator interpretation and narration services as the desktop reader. It uses the verified worker and GGUF in the executable’s adjacent `runtime` folder. This entry point does not initialize Steam, Tauri’s event loop or a native window.

The directory must be an ordinary local directory named `agent-profiles/NAME`, with up to 64 ASCII letters, digits, hyphens or underscores in the profile name. The host creates a missing profile, refuses linked profile paths and shared save database hard links, and locks the profile while playing. Copy an adventure before opening it. An agent session can run alongside a normal player or sessions with different names.

Each UTF-8 JSON line has a string `id`, a command name `cmd` and an `args` object. Commands reuse the reader’s invoke names and argument shapes. Replies have the same ID with either `value` or `error`. There may be several outstanding requests, with replies arriving out of order. There is no listening TCP port.

```json
{"id":"1","cmd":"host_call","args":{"input":"{\"version\":1,\"command\":{\"op\":\"workspace\"}}"}}
{"id":"2","cmd":"model_status","args":{}}
{"id":"3","cmd":"model_load","args":{}}
```

`host_call` carries normal host requests, including the receipt-based submit, prepare, commit and retry operations. The reader orchestrates those calls with `creator_named_parties`, `creator_turn_interpret` and `creator_turn_voice`. Its visible reply, stored voice preference and accepted receipt together describe what the player saw. Model readiness alone is insufficient to identify the origin of a reply.

For detached renderer qualification, `player_assets` returns the SHA-256 and byte length of the packaged Tauri context’s embedded `app.js` and `style.css`. Compare these with the supplied renderer before playing through that renderer.

Studio transfers use the selected session’s `exchange` directory. The allowlist in `src-tauri/src/player_stdio.rs` also covers reader preferences, memories, episode recaps, forks and local Workshop cache inspection. A separate `--host-stdio` development harness remains available for its original synthetic checks.

`dialogue_model_catalog` reads the selected profile's model catalog. Its `manage_files` flag is false in background sessions, which can use `select_dialogue_model` to test and select an already installed model through the same verified native selection path as the desktop. Download, import and removal stay in the desktop app.

`model_status` reports `file_picker_available: false` for background sessions. The generic model-file picker requires a native desktop window; background model loading and status refresh use the already installed files. If package files are missing, use a complete installation and retain the existing player data.

Send `{"id":"stop","cmd":"shutdown","args":{}}` and await its acknowledgement and process exit. EOF from the controlling process also closes the session. The service drains accepted requests, retires its own inference worker and closes its own story sessions.
