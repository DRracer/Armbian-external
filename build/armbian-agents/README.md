# armbian-agents

Sign-in and usage limits of AI coding agents: Claude Code, Codex and
OpenCode. For any desktop. The GNOME panel is
`gnome-shell-extension-armbian-agents`.

## Commands

| Command | Result |
|---|---|
| `armbian-agents status [--refresh] [--json]` | Show the agents. `--refresh` asks them again and writes the status file. |
| `armbian-agents login <agent>` | Install the CLI if needed, then sign in. Prints JSON event lines. OpenCode: open the desktop client, which has its own sign-in. |
| `armbian-agents run [<agent>] [--here]` | Start an agent in `~/Work`, in a new terminal or in this one. OpenCode: the desktop client (`opencode-desktop`), installed if needed. `--here` and systems without it: the CLI. |
| `armbian-agents default [<agent>]` | Show or set the default agent. |
| `armbian-agents install <agent>` | Install the CLI from the Armbian repository. polkit asks for the password. |

Agents: `claude`, `codex`, `opencode`.

## Status file

`$XDG_STATE_HOME/armbian/agents/status.json` (default
`~/.local/state/armbian/agents/status.json`):

```json
{
  "version": 1,
  "updated": "2026-12-16T22:39:03+00:00",
  "default": "claude",
  "agents": [
    {
      "id": "claude",
      "name": "Claude",
      "installed": true,
      "signedIn": true,
      "expired": false,
      "plan": "Max 5x",
      "account": "user@example.com",
      "accountId": "the account ID of the agent's own sign-in",
      "limits": [
        {"kind": "session", "label": "", "used": 0.19, "resetsAt": "2026-12-17T03:30:00+00:00"},
        {"kind": "week", "label": "", "used": 0.24, "resetsAt": "2026-12-20T05:00:00+00:00"},
        {"kind": "week", "label": "Fable", "used": 0.07, "resetsAt": "2026-12-20T05:00:00+00:00"}
      ],
      "tokens": {"today": 120000, "week": 2400000},
      "note": "",
      "stale": false,
      "updated": "2026-12-16T22:39:03+00:00"
    }
  ]
}
```

- `kind`: `session`, `week` or `month`. `label`: a model that has its own
  limit in that window, else empty.
- `accountId`: the account ID from the agent's sign-in file. Old limits are
  used again only for the same, non-empty ID or e-mail.
- `used`: 0 to 1.
- `tokens`: new input and output tokens from the local session logs, for
  today and the last 7 days.
- `stale`: the last check failed. `limits` are the last known ones, and
  `note` says why.

## Login events

`armbian-agents login` prints one JSON object per line:

| `event` | Fields | Meaning |
|---|---|---|
| `status` | `text` | Progress. |
| `url` | `url` | The sign-in page. The CLI opens it in the browser. |
| `code` | `code` | A code to confirm on the sign-in page. |
| `input` | `text` | Write the code that the page shows to stdin, with a newline. |
| `terminal` | `text` | The sign-in goes on in a terminal window or in the desktop client. Its result shows in the status file. |
| `done` | `text` | Finished. |
| `error` | `text` | Failed. |

## Translations

gettext domain `armbian-agents`. Add a language as `po/<lang>.po` and to
`po/LINGUAS`.
