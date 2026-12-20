# Send a fix upstream

Upstream projects own most of the code that Armbian ships. A fix upstream reaches every
distribution, and Armbian does not have to carry it forever.

For a kernel or U-Boot bug, do both:

1. Carry the patch in the Armbian build framework, so that Armbian users get the fix now.
   See `/usr/share/armbian-agent-skills/armbian-build/references/kernel-uboot.md`
   (`kernel-patch`, `uboot-patch`, `rewrite-kernel-patches`). Put the upstream link in the
   patch description when it exists.
2. Send the patch upstream, as below.

Upstream projects review patches by e-mail or merge request. The agent never sends anything.
It prepares the patch and the command. The user reviews, signs and sends.

## Linux kernel

Read first, in full: https://docs.kernel.org/process/submitting-patches.html and
https://docs.kernel.org/process/coding-assistants.html. They are the rules.
Their main points for an AI agent:

- Do not add `Signed-off-by`. Only the person who sends the patch certifies the Developer
  Certificate of Origin. The user adds it after review.
- For a bug that is not trivial, make a reproducer first. If the bug does not reproduce, stop.
- The fix must build without new warnings and pass `scripts/checkpatch.pl`.
- Say in the patch what was not built or tested. Maintainers ignore unverified reports.
- Be open about tool use: which tool helped and how. See
  https://docs.kernel.org/process/generated-content.html.
- Security bugs follow a different path: https://docs.kernel.org/process/security-bugs.html.

Steps:

1. Search for an existing patch: `https://lore.kernel.org/all/?q=<words>`.
2. Check that the bug is in mainline, not only in a vendor kernel. Armbian `vendor` kernels are
   vendor trees: send those fixes to Armbian only. Armbian `edge` is close to mainline.
3. Work in a mainline tree (or the subsystem tree that `MAINTAINERS` names):
   `git clone --depth=100 https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git`
4. Make the fix. Build the changed parts. For device tree changes, also run `make dtbs_check`
   for the affected files.
5. Commit the fix. Commit message: what is wrong, why, and how the patch fixes it. For a
   regression, add a `Fixes:` line: `git log -1 --format='Fixes: %h ("%s")' --abbrev=12 <bad-commit>`.
   Subject: `<subsystem>: <driver>: <change>`, as `git log --oneline <file>` shows for that file.
6. Check the style of that commit: `./scripts/checkpatch.pl --strict --no-signoff -g HEAD`.
   The commit has no sign-off yet: the user adds it in step 9.
7. Make the patch: `git format-patch -1`. For a new version, add the version: `git format-patch -v2 -1`.
8. Find the recipients: `./scripts/get_maintainer.pl <patch-file>`
9. Give the user the patch, the recipients and the send command. The user signs first
   (`git commit --amend -s --no-edit`, then `git format-patch` again) and sends with one of:
   - `b4 send` (package `b4`; it can send through the kernel.org web endpoint, no mail server):
     https://b4.docs.kernel.org/en/latest/contributor/send.html
   - `git send-email --to=<list> --cc=<maintainers> <patch>` (package `git-email`)

Replies come by e-mail. Help the user answer review comments and prepare `v2`.

## U-Boot

Rules: https://docs.u-boot.org/en/latest/develop/sending_patches.html
Source: https://source.denx.de/u-boot/u-boot

The tools are in the U-Boot tree: `./scripts/checkpatch.pl` and `./scripts/get_maintainer.pl`.
The mailing list is `u-boot@lists.u-boot-project.org`. `patman` prepares series. It is not in the
U-Boot tree anymore: the rules page says how to install it.
The same rules apply: the user signs and sends.

## Debian and Ubuntu packages

A bug in a package that Armbian does not change belongs to the distribution:

| Distribution | Report | Fix |
|---|---|---|
| Debian | `reportbug <package>` (package `reportbug`), rules: https://www.debian.org/Bugs/Reporting | Merge request on https://salsa.debian.org |
| Ubuntu | `ubuntu-bug <package>` (package `apport`), or `https://bugs.launchpad.net/ubuntu/+source/<package>` | Patch or merge proposal on Launchpad |

First check that Armbian did not change the package: `apt-cache policy <package>` shows its origin.

## Desktop and system projects

| Project | Tracker |
|---|---|
| GNOME (Shell, Mutter, apps) | https://gitlab.gnome.org (one project per component) |
| KDE Plasma and apps | https://bugs.kde.org |
| Xfce | https://gitlab.xfce.org |
| Cinnamon | https://github.com/linuxmint/cinnamon |
| COSMIC | https://github.com/pop-os/cosmic-epoch (and the component repositories under pop-os) |
| Hyprland | https://github.com/hyprwm/Hyprland |
| Mesa (GPU drivers) | https://gitlab.freedesktop.org/mesa/mesa |
| PipeWire | https://gitlab.freedesktop.org/pipewire/pipewire |

Check the version: a bug that the newest upstream release fixes needs a package update, not a new
report. Search the tracker before you write.
