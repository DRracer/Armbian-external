---
name: armbian-contribute
description: Turn a problem that the user found into a fix that others get - find which project owns the broken file, check for existing issues and pull requests, make and test the fix, and open a pull request to Armbian (build framework, armbian-config, external packages, documentation, board data) or send a patch upstream (Linux kernel, U-Boot, Debian, Ubuntu, desktop projects). Use when the user wants to fix a bug for everyone, report it, send a patch, open a pull request, or asks "where do I fix this" or "how do I contribute".
---

# Contribute a fix

A fix on one machine helps one user. A pull request helps every Armbian user.
Work in this order:

1. Find the project that owns the problem.
2. Search for an existing issue, pull request or upstream patch.
3. Reproduce the problem. Make the smallest fix. Test it.
4. Prepare the commit and the pull request text. Show both to the user.
5. Publish only after the user says yes.

## Rules

- **Publishing is the user's decision.** Pushing a branch, opening a pull request or an issue,
  commenting, and sending a patch email are public and permanent. Show the exact text and the
  diff first. Act only after an explicit yes for that action.
- The user is the author. Use the user's git name and e-mail (`git config user.name`,
  `git config user.email`). Never invent them.
- `Signed-off-by:` certifies the Developer Certificate of Origin. Only a person can give it.
  Commit without it. The user reads the diff, then signs: `git commit --amend -s --no-edit`.
  The Linux kernel says this explicitly: AI agents must not add `Signed-off-by`.
- Be open about AI help. Many projects ask for it, for example the Linux kernel. Read the project's
  current policy. Say in the commit message or pull request which tool helped and how it was tested.
- The user must understand and stand behind each change. Explain the diff in plain words.
- Never include passwords, keys, tokens, serial numbers or private logs. Check the diff and the text.
- One problem per pull request. Keep unrelated clean-ups out.

## 1. Find the owner

Find the package that ships the broken file, then the project of that package:

```
dpkg -S /path/to/file              # package that owns the file
apt-cache policy <package>         # where it comes from (apt.armbian.com or the distribution)
```

| Package or area | Project | Repository |
|---|---|---|
| `linux-image-*`, `linux-dtb-*`, `linux-headers-*` (kernel, device tree, kernel config) | Armbian build framework, and upstream Linux | https://github.com/armbian/build |
| `linux-u-boot-*` (bootloader) | Armbian build framework, and upstream U-Boot | https://github.com/armbian/build |
| `armbian-bsp-cli-*`, `armbian-firmware*`, `armbian-zsh`, `armbian-plymouth-theme`, boot scripts, `/boot/armbianEnv.txt` defaults, Armbian systemd services | Armbian build framework | https://github.com/armbian/build |
| Board config, image contents, build failure | Armbian build framework | https://github.com/armbian/build |
| `armbian-config`, `armbian-install`, desktop install and branding (`module_desktops`), software modules | armbian-config | https://github.com/armbian/configng |
| Other packages from apt.armbian.com, for example `armbian-firstrun-gui`, `armbian-agents`, this package, third-party apps | Armbian external packages | https://github.com/armbian/external |
| Documentation page on docs.armbian.com | Armbian documentation | https://github.com/armbian/documentation |
| Board install notes, pinouts, schematics, board images | Armbian website data | https://github.com/armbian/armbian.github.io |
| Package from Debian or Ubuntu, unchanged by Armbian | The distribution, then the upstream project | See `/usr/share/armbian-agent-skills/armbian-contribute/references/upstream.md` |

For an external package, check that it is there:
`https://raw.githubusercontent.com/armbian/external/main/build/<package>.yaml` or `mirror/<package>.yaml`.

Kernel and U-Boot bugs: fix them in Armbian (a patch in the build framework) so that users get
the fix soon. If the bug is also in the mainline source, send the patch upstream too.
Read `/usr/share/armbian-agent-skills/armbian-contribute/references/upstream.md`.

## 2. Search first

```
gh search issues --repo armbian/<repo> '<words>'
gh search prs --repo armbian/<repo> '<words>'
```

Without the GitHub CLI: `https://api.github.com/search/issues?q=repo:armbian/<repo>+<words>`.
Also search the forum (see the sources page) and, for kernel bugs, https://lore.kernel.org.

If a fix exists: tell the user, link it, and offer to test it. A test report is a useful contribution.

## 3. Make and test the fix

Get the repository. With a GitHub account, fork it:

```
gh repo fork armbian/<repo> --clone --remote
cd <repo>
git switch -c <short-topic-name>
```

Without a GitHub account, clone it and prepare a patch file (`git format-patch -1`) for the user.

Test before you publish:

| Project | Test |
|---|---|
| build | Build the affected artifact: `./compile.sh kernel`, `uboot` or `build` for the board. Boot the result on the board when possible. Kernel and U-Boot patches: see `/usr/share/armbian-agent-skills/armbian-build/references/kernel-uboot.md` (`kernel-patch`, `rewrite-kernel-patches`). |
| configng | Assemble the checkout: `tools/config-assemble.sh -p`. Then run the changed module from the checkout: `sudo bin/armbian-config --api <module> <command>`. The installed files in `/usr/lib/armbian-config/` are assembled bundles: do not copy source files there. Run the repository tests if they exist (`tests/`). |
| external | `python3 -m extpkg validate` and `python3 -m unittest discover -s tests -t .`. Read the repository `CLAUDE.md`. |
| documentation | Check the Markdown and the links. The page list is in `mkdocs.yml`. |

Read the repository guide before you write: `CONTRIBUTING.md`, `AGENTS.md` or `CLAUDE.md`, and
`.github/PULL_REQUEST_TEMPLATE.md`.

## 4. Commit and pull request text

Armbian style (from the `AGENTS.md` of the build framework):

- Short text. Reviewers read many pull requests.
- State the goal and the expected result. Do not describe how: the diff shows it.
- Simplified Technical English: one idea per sentence, at most 20 words, active voice.
- Commit subject: `<area>: <what changes>`, for example `rockchip64: enable NVMe on Rock 5C`,
  `module_docker: keep data on remove`. Look at `git log --oneline` for the usual areas.
- Pull request text: the problem, the result, how you tested, and **which boards you tested**.
  Link the issue or forum topic. Fill in the template of the repository.
- Issue reports: the steps and the logs to reproduce the problem.

```
git add <files>
git commit                         # no Signed-off-by: the user adds it after review
```

Then ask the user to review the diff (`git show`) and to sign: `git commit --amend -s --no-edit`.

## 5. Publish, after the user says yes

```
git push -u origin <short-topic-name>
gh pr create --repo armbian/<repo> --base main --title '<subject>' --body-file <text-file>
```

After that: watch the checks (`gh pr checks <number> --repo armbian/<repo>`) and the review
comments (`gh pr view <number> --repo armbian/<repo> --comments`). Fix what the reviewers find
with new commits on the same branch. Answer each comment. Ask the user before each push.

## Report instead of fix

If the fix is not clear, help the user write an issue: what happened, what was expected, the
steps, the board, the image name, the kernel (`uname -r`), and logs. The `armbian-debug` skill
has a reporting reference: `/usr/share/armbian-agent-skills/armbian-debug/references/reporting.md`.

## Sources

- Shared sources page: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Build framework contributing guide: https://github.com/armbian/build/blob/main/CONTRIBUTING.md
- armbian-config contributing guide: https://github.com/armbian/configng/blob/main/CONTRIBUTING.md
- External packages guide: https://github.com/armbian/external/blob/main/CONTRIBUTING.md
- Kernel patch workflow in Armbian: `/usr/share/armbian-agent-skills/armbian-build/references/kernel-uboot.md`
