# Conventions for skills in armbian-agent-skills

Not installed. Read before you add or change a skill.

## Readers

AI agents on an Armbian machine: Claude Code, OpenCode with a cloud model, or
OpenCode with a small local model (3-30B). Write so that a small model gets it right.

## Layout

```
skills/<name>/SKILL.md              entry point, at most about 250 lines
skills/<name>/references/<topic>.md details, loaded on demand
```

- `<name>`: lowercase, `armbian-` prefix (except `armbian` itself), equal to the directory name.
- The package installs `skills/` to `/usr/share/armbian-agent-skills/`.
- Link a reference with its full installed path, for example
  `/usr/share/armbian-agent-skills/armbian-desktop/references/gnome.md`.
  Say when to read it: "For GNOME, read ...".
- Link the shared sources page: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.
- `tests/check-skills skills` must pass.

## Frontmatter

```
---
name: <name>
description: <what it covers, then "Use when ..."; at most 1024 characters, one line>
---
```

The description decides when an agent loads the skill. Name the tasks and the
words users say.

## Content rules

1. Armbian tools first: `armbian-config --api <module> <command>`, `armbian-install`,
   `armbianmonitor`. Then the standard Debian/Ubuntu tool. The `armbian` skill describes
   armbian-config; do not repeat it, link it.
2. Every command, option, file path and package name must exist on Debian trixie,
   Ubuntu noble or Ubuntu resolute. Check it: `--help` or `man` in a container
   (`docker run --rm debian:trixie ...`, `ubuntu:noble`, `ubuntu:resolute` if the image exists),
   the package file list (`apt-file`), the source, or the test VM. If a detail differs
   between releases, say so. If you cannot check a detail, leave it out, or tell the agent
   to check `<command> --help` first.
3. Root: commands that need root start with `sudo`. The agent cannot type a password:
   it runs `sudo -n true` first; if that fails, it shows the command and asks the user to run it.
4. Ask the user before: erasing or repartitioning disks, removing packages or data, changing
   the kernel or bootloader, reboot or power off, changing the network that the agent's
   connection uses, firewall changes that can lock out SSH, uploading logs.
5. Desktop settings belong to the desktop user. Never run desktop setting tools with `sudo`.
6. Prefer read-only checks first, then the change, then a check of the result.
7. Each skill ends with a "Sources" part: the Armbian documentation pages, the forum
   section if one fits, and upstream documentation, as listed in `sources.md`.
8. Never write the name of the upstream project that the Armbian Hyprland session comes
   from. Call it "the Armbian Hyprland session". The check script refuses that name.

## Style

ASD-STE100 Simplified Technical English. One idea per sentence, at most 20 words.
Active voice. Imperative for instructions. One term per concept. Commands in code blocks.
Tables for choices. No filler, no marketing.

## Generated data

Do not edit these files by hand. The weekly workflow `.github/workflows/data-agent-skills.yml`
writes them again and opens a bump pull request when they change.

| Files | Tool | Source |
|---|---|---|
| `skills/armbian-boards/references/boards.tsv` | `tools/gen-board-data <build> <armbian.github.io>` | armbian/build `config/boards`; armbian/armbian.github.io `board-*` file names (the files stay online) |
| `skills/armbian/references/modules.tsv` | `tools/gen-config-data <configng>` | armbian/configng `tools/modules` |

`tests/check-modules` fails when a skill names an armbian-config module or command that
`modules.tsv` does not have. The workflow also checks every plain link in the skills.
Prefer a generated catalog to a hand-written list that goes stale.
