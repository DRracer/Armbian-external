# Build troubleshooting

Read this when a build fails or behaves in an unexpected way.

## 1. Read the logs

Each run writes logs to `output/logs/`. Older logs move to `output/logs/archive/`.

| File | Content |
|---|---|
| `output/logs/log-<command>-<uuid>.log` | Full log as plain text. Read this one. |
| `output/logs/log-<command>-<uuid>.log.ans` | Same log with colours. |
| `output/logs/summary-<command>-<uuid>.md` | Short summary. |
| `output/logs/log-<command>-<uuid>.raw.tar` | Raw logs, only with `RAW_LOG=yes`. |

Find the error:

```
ls -t output/logs/*.log | head -n 1
grep -nE 'ERROR|error:|Failed|failed to|exit_with_error|\[💥\]' "$(ls -t output/logs/*.log | head -n 1)" | head -n 40
```

The first error is the important one. Show the user the error line and about 20 lines before it.

More output in the next run: `DEBUG=yes` (implies `SHOW_LOG=yes` and `SHOW_DEBUG=yes`).

## 2. Common failures

| Error or symptom | Cause | Fix |
|---|---|---|
| `permission denied` on `/var/run/docker.sock` | User not in group `docker` | `sudo usermod -aG docker $USER`, then log in again. Ask first. |
| Docker not found, old Docker | Docker missing or too old | Install Docker from the distribution or docker.com. Update the host. |
| `Low free space left` | Less than 10 GiB free in `output/` or `cache/` | Free disk space. `CLEAN_LEVEL=oldcache`, `./compile.sh docker-purge` (ask first). |
| Interactive dialog appears | A switch is missing | Give `BOARD`, `BRANCH`, `RELEASE`, `BUILD_MINIMAL`, `BUILD_DESKTOP`, `KERNEL_CONFIGURE=no`, and `DESKTOP_*` for desktops. |
| `BRANCH not found for board` | Branch not in `KERNEL_TARGET` | Choose a branch from the board file. |
| `KERNEL_CONFIGURE=yes is not supported anymore` | Old switch | Use `KERNEL_CONFIGURE=no`, or the `kernel-config` command. |
| `lib.config is not supported anymore` | Old userpatches file | Move the settings to `userpatches/config-<name>.conf`. |
| `Failed to apply N patches` | Patch does not fit the source (kernel bump, own patch) | `DEBUG_PATCHING=yes` shows the failing hunk. Fix or rebase the patch (`rewrite-kernel-patches`). |
| `customize-image.sh exited with error` | Error in the own script | Read the lines before it. Test the commands in the chroot logic. |
| Download or git fetch errors, timeouts | Network, mirror, GitHub rate limit | Retry. `REGIONAL_MIRROR=china` or `DOWNLOAD_MIRROR`, `GITHUB_TOKEN` for rate limits. |
| apt errors in the chroot (`404`, `Hash Sum mismatch`) | Distribution mirror out of sync | Retry later. Use another mirror. |
| Kernel build stops with low memory, BTF step | Not enough RAM for BTF | `KERNEL_BTF=no`, or fewer threads (`CPUTHREADS`). |
| `exec format error`, chroot fails | No binfmt/qemu for the target architecture | Use the Docker build. On a native build, run `./compile.sh requirements`. |
| Old result after a change | Cached artifact | `ARTIFACT_IGNORE_CACHE=yes`, or `CLEAN_LEVEL=make-kernel` for the kernel. |
| Native build refused | Host is not a supported release | Build in Docker (default). `NO_HOST_RELEASE_CHECK=yes` skips the check at own risk. |
| Loop device or mount errors | Container without privileges, or no free loop device | Keep `DOCKER_PRIVILEGED=yes` (default). `losetup -a` lists loop devices. |

## 3. Share a log

`SHARE_LOG=yes` uploads the full log to `paste.armbian.com` and prints a URL. The log contains
local paths and environment details. Ask the user before you use it.

Without `SHARE_LOG`, the build prints a `curl` command to upload the log by hand.

## 4. Report a build bug

1. Update the framework first: `git pull`. Run the build again.
2. Search the issues:
   `https://api.github.com/search/issues?q=repo:armbian/build+<words>` or
   `gh search issues --repo armbian/build <words>`.
3. Open an issue at https://github.com/armbian/build/issues with: what happened, the steps
   (full `compile.sh` command), the branch of the framework, the host OS, WSL2 or not, and the
   log URL (`SHARE_LOG=yes`, with the user's consent).

## 5. CI notes

- Armbian CI runners set `CI=true`. Then the build container gets the host Docker credentials and
  `OCI_TARGET_BASE`, to push artifacts to a registry. Do not set it for local builds.
- Under GitHub Actions, `SHARE_LOG=yes` also sets the `logs_url` output.
- `403 (unauthenticated - 60 requests/hour per IP)`: set `GITHUB_TOKEN`, for example
  `GITHUB_TOKEN=$(gh auth token) ./compile.sh ...`.
- Pull requests to `armbian/build` name the tested boards.

## Sources

- Diagnostics switches: https://docs.armbian.com/build-framework/switches/diagnostics/
- Host and Docker switches: https://docs.armbian.com/build-framework/switches/host-docker/
- Getting started: https://docs.armbian.com/build-framework/getting-started/
- Mirrors and proxies: https://docs.armbian.com/build-framework/switches/proxies-mirrors/
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
