---
name: armbian-ai
description: Run AI models locally on an Armbian board or PC - check what the machine can run (RAM, zram and swap, CPU cores, GPU, NPU such as the RK3588 rknpu), Ollama (install, service, pull and run, models that fit 4, 8, 16 or 32 GB RAM, API on port 11434, bind address, model storage and how to move it), llama.cpp (package or build, GGUF files, threads, llama-server), Open WebUI in Docker, a local model as provider for OpenCode, performance (quantization, context size, threads, thermal throttling), limits of NPU acceleration. Use when the user asks to run a local LLM, a chatbot or an offline AI model, install Ollama or llama.cpp, asks which model fits the board, why the model is slow or runs out of memory, how to reach the Ollama API from another machine, how to use the NPU, or how to connect OpenCode or a web chat page to a local model.
---

# Local AI models on Armbian

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

Ask the user before you:

- download a model or an installer (1 GB to 20 GB each). Tell the size and the free disk space first.
- make the Ollama API or a chat page reachable from the network, or change the firewall,
- remove models, the Ollama install or container data,
- change the kernel branch or reboot.

armbian-config has no module for Ollama, llama.cpp or Open WebUI. This skill uses the upstream install methods.
Docker itself comes from armbian-config: `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.

## 1. What can this machine run

```
uname -m                                   # aarch64, x86_64, armv7l, riscv64
. /etc/armbian-release; echo "$BOARD $BOARDFAMILY $BRANCH"
free -h                                    # column "available" is the limit for a model
swapon --show; zramctl
nproc; lscpu -e=CPU,MAXMHZ                 # fast and slow cores have different MAXMHZ
df -h / /usr/share/ollama 2>/dev/null      # free space for models
```

| Fact | Result |
|---|---|
| `armv7l` (32-bit) or `riscv64` | Ollama has no build. Use llama.cpp from source (section 4). Expect very low speed. |
| RAM below 4 GB | Only models of about 1 GB. See the table in section 3. |
| Model larger than the available RAM | It swaps or the kernel stops it. zram and swap do not make it usable. Take a smaller model. |
| Root on an SD card | Models fill the card. Put the models on NVMe, SSD or eMMC (section 3, "Settings and storage"). |

The model runs on the CPU on most ARM boards. The number of fast cores and the RAM speed set the token rate.

### GPU and NPU, read-only

```
lspci -nn 2>/dev/null | grep -i -E 'vga|3d|display|accelerat'     # PCI machines: GPU and NPU
find /proc/device-tree -maxdepth 2 -iname '*npu*' 2>/dev/null     # ARM boards: NPU node
sudo dmesg | grep -i -E 'rknpu|rocket|npu'
ls /dev/accel/ 2>/dev/null                                        # kernel accelerator devices
lsmod | grep -i -E 'rocket|panthor|panfrost|nvidia|amdgpu|i915|xe'
```

| Machine | State |
|---|---|
| x86 PC with NVIDIA or AMD GPU | The Ollama installer detects the GPU. Check with `ollama ps` (section 2). The GPU driver must work first. |
| ARM board with Mali or other integrated GPU | Ollama uses the CPU. A Vulkan build of llama.cpp can exist (section 4). It is not tested by this skill. |
| RK3588 and RK356x, `BRANCH=vendor` | The vendor kernel has the `rknpu` driver built in. See section 7. |
| RK3588, `BRANCH=current` or `edge` | The kernel has the open `rocket` driver as a module. Ollama and llama.cpp do not use it. See section 7. |

## 2. Ollama: install and service

Ollama is not a Debian or Ubuntu package on trixie, noble or resolute. Upstream documents an install script.
The script supports `x86_64` and `aarch64` only. It downloads about 1.8 GB. Ask first.

```
command -v ollama && ollama -v             # already installed?
sudo apt install curl zstd
curl -fsSL https://ollama.com/install.sh -o /tmp/ollama-install.sh
sh /tmp/ollama-install.sh
```

Read `/tmp/ollama-install.sh` before you run it. The script calls `sudo` itself. If `sudo -n true` fails, the user runs the last command in a terminal.
The same command updates Ollama.

What the script makes:

| Item | Value |
|---|---|
| Binary | `/usr/local/bin/ollama` (or `/usr/bin/ollama`), libraries in `lib/ollama` next to `bin` |
| Service | `/etc/systemd/system/ollama.service`, runs `ollama serve`, enabled at boot |
| User and group | `ollama`, home `/usr/share/ollama`. The calling user joins the group `ollama`. |
| Models | `/usr/share/ollama/.ollama/models` |
| API | `127.0.0.1:11434`, local only, no password |

Check the result:

```
systemctl is-active ollama
journalctl -u ollama -b --no-pager | tail -30
curl -s http://127.0.0.1:11434/api/version
```

Uninstall: follow https://docs.ollama.com/linux, part "Uninstall". It deletes the models. Ask first.

## 3. Ollama: models

```
ollama pull llama3.2:3b                    # download
ollama run llama3.2:3b "Say hello."        # one answer, then exit
ollama run --verbose llama3.2:3b "Say hello."   # also prints "eval rate" in tokens per second
ollama run llama3.2:3b                     # chat; /bye ends it
ollama list                                # models on disk
ollama ps                                  # loaded models, column PROCESSOR: CPU or GPU
ollama show llama3.2:3b                    # parameters, context length, capabilities
ollama stop llama3.2:3b                    # unload from RAM
ollama rm llama3.2:3b                      # delete from disk. Ask first.
```

### Which model fits

Rule: download size plus 1 to 2 GB must be below the available RAM. A larger context needs more RAM.
The sizes are the default tags (4-bit quantization) of the Ollama library, read in December 2026.
Tags change: check https://ollama.com/library before you pull.

| RAM | Size limit | Examples (download size) |
|---|---|---|
| 4 GB | about 2.5 GB | `gemma3:1b` (0.8 GB), `llama3.2:1b` (1.3 GB), `llama3.2:3b` (2.0 GB), `qwen3:4b` (2.5 GB) |
| 8 GB | about 5 GB | `gemma3:4b` (3.4 GB), `qwen2.5-coder:7b` (4.7 GB), `qwen3:8b` (5.2 GB) |
| 16 GB | about 10 GB | `gemma3:12b` (8.2 GB), `qwen2.5-coder:14b` (9.0 GB), `qwen3:14b` (9.3 GB) |
| 32 GB | about 20 GB | `gemma3:27b` (17.4 GB), `qwen3:30b` (18.6 GB), `qwen2.5-coder:32b` (19.9 GB) |

A model that fits can still be slow on a CPU. Start with a small model and measure with `--verbose`.
A desktop session uses 1 to 2 GB of the RAM. Count it.

### Settings and storage

Settings are environment variables of the service: context length, bind address, model folder, keep-alive time.
Models are in `/usr/share/ollama/.ollama/models`. On an SD card, move them to a disk.
How to set a variable and how to move the models:
`/usr/share/armbian-agent-skills/armbian-ai/references/ollama.md`.

### API and network

```
curl -s http://127.0.0.1:11434/api/tags                 # models on disk, JSON
curl -s http://127.0.0.1:11434/api/generate -d '{"model":"llama3.2:3b","prompt":"Say hello.","stream":false}'
```

An OpenAI-compatible API is at `http://127.0.0.1:11434/v1/`. Clients that demand an API key accept any text.

The API has no login. Each client that reaches the port can run, pull and delete models.
To serve the LAN, ask the user first. Then set `OLLAMA_HOST=0.0.0.0:11434` (see `references/ollama.md` above).
Then limit the port to the LAN with the firewall: `/usr/share/armbian-agent-skills/armbian-security/references/firewall.md`.
Never forward port 11434 from the internet. For remote use, take a VPN or an SSH tunnel:

```
ssh -N -L 11434:127.0.0.1:11434 <user>@<board>
```

## 4. llama.cpp

llama.cpp runs GGUF model files directly. Use it for 32-bit ARM, RISC-V, a Vulkan test, or for fine control.
Package on Ubuntu resolute, build from source on trixie and noble, options, threads and the server:
`/usr/share/armbian-agent-skills/armbian-ai/references/llama-cpp.md`.

Short form on Ubuntu resolute:

```
sudo apt install llama.cpp-tools
llama-cli -hf ggml-org/gemma-3-1b-it-GGUF -t 4 -c 4096 -st -p "Say hello."
```

`-hf` downloads the file from huggingface.co (here about 0.8 GB). Ask first. `-st` exits after one answer.

## 5. Web chat page and OpenCode

- Open WebUI in Docker, with Ollama on the same machine:
  `/usr/share/armbian-agent-skills/armbian-ai/references/frontends.md`.
- `llama-server` has its own small chat page on its port. No more software is necessary.

### OpenCode with a local Ollama model

OpenCode finds an Ollama server on `http://127.0.0.1:11434` by itself. It lists the models under `/models`.
This is the behavior of the current OpenCode documentation. Older versions need an explicit provider block:
read https://opencode.ai/docs/providers/ if the models do not show.

For Ollama on another machine, write `~/.config/opencode/opencode.json`:

```
{
  "$schema": "https://opencode.ai/config.json",
  "providers": {
    "ollama": {
      "settings": { "baseURL": "http://192.168.1.50:11434/v1" }
    }
  }
}
```

Rules for a useful agent model:

- The model must support tool calls. `ollama show <model>` lists `tools` under "Capabilities".
- A context of 4096 tokens is too small for a coding agent. Set `OLLAMA_CONTEXT_LENGTH` to 16384 or more (`references/ollama.md`).
  Check the RAM use after that with `ollama ps` and `free -h`.
- Small models can fail at tool calls and long tasks. Tell the user this limit.
- For `llama-server` or another OpenAI-compatible server, use the "custom provider" part of the same documentation page.

## 6. Performance

Measure first: `ollama run --verbose <model> "<prompt>"` prints the eval rate. `llama-bench -m <file>` does the same for llama.cpp.

| Lever | Effect |
|---|---|
| Smaller model | The largest gain. |
| Quantization | 4-bit (`q4_K_M`, the usual default) is the standard choice. 8-bit and 16-bit files are larger and slower. Below 4-bit the answers get worse. |
| Context size | A larger context needs more RAM and more time for long prompts. Do not set more than the task needs. |
| Threads | Use the number of fast cores, not all cores. On RK3588 that is 4. llama.cpp: `-t 4`. Ollama API: `"options":{"num_thread":4}`. |
| Keep the model loaded | The first request loads the model from disk. Raise `OLLAMA_KEEP_ALIVE` if each request starts slow. |
| Storage | NVMe or SSD loads a model much faster than an SD card. |
| Free RAM | Close the browser and other large programs. `free -h` must show the model size as available. |

Heat: a model loads all cores for minutes. A board without a heat sink or fan throttles and the token rate falls.

```
for z in /sys/class/thermal/thermal_zone*; do echo "$(cat $z/type): $(( $(cat $z/temp) / 1000 )) C"; done
cat /sys/devices/system/cpu/cpufreq/policy*/scaling_cur_freq
```

Read these during a run. Throttling, resets under load and power problems:
`/usr/share/armbian-agent-skills/armbian-debug/references/power-thermal.md`.
Slow machine and memory pressure: `/usr/share/armbian-agent-skills/armbian-debug/references/performance.md`.

| Symptom | Cause |
|---|---|
| The process ends, `dmesg` shows "Out of memory" | Model plus context is larger than the RAM. Take a smaller model or context. |
| Very slow, the disk works all the time | The model does not fit in RAM. Same fix. |
| Fast at first, slow after a minute | Thermal throttling. Add cooling. |
| `ollama ps` shows CPU on a PC with a GPU | GPU driver missing or the model is larger than the video memory. `journalctl -u ollama -b` shows the reason. |

## 7. NPU: limits

Say this plainly to the user:

- Ollama and llama.cpp do not use the NPU of an ARM board. They run on the CPU.
- The Rockchip NPU (RK3588, RK356x) needs the vendor kernel (`BRANCH=vendor`, driver `rknpu`) and the Rockchip
  user-space runtimes. Debian and Ubuntu do not have those runtimes as packages. Models need a conversion to the vendor format.
  The runtime version must match the driver version in the kernel.
- The mainline kernels (`current`, `edge`) have the open `rocket` driver for the RK3588 NPU. Its user-space part is in Mesa.
  Ollama and llama.cpp do not use it.
- This skill gives no NPU recipe. None was tested. Do not invent one.
- If the user wants to try, give the upstream sources (below) and the board forum section. Tell the user the result is not sure.
- A change of the kernel branch for the NPU is a kernel change. Ask first: `/usr/share/armbian-agent-skills/armbian/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian forum, software: https://forum.armbian.com/forum/203-software-applications-userspace/
- Ollama: https://docs.ollama.com/linux, https://docs.ollama.com/faq, https://docs.ollama.com/api, model library https://ollama.com/library
- llama.cpp: https://github.com/ggml-org/llama.cpp, build https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md
- Open WebUI: https://docs.openwebui.com
- OpenCode providers and configuration: https://opencode.ai/docs/providers/, https://opencode.ai/docs/config/
- Rockchip NPU, vendor runtimes: https://github.com/airockchip/rknn-toolkit2, https://github.com/airockchip/rknn-llm
- Rockchip NPU, open driver: https://docs.kernel.org/accel/rocket/index.html
- On this machine: `ollama --help`, `ollama serve --help`, `llama-server --help`, `journalctl -u ollama`
