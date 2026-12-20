# llama.cpp on Armbian

Read this to install llama.cpp, run a GGUF model file, set threads, or run `llama-server`.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

## 1. Get it

| Release | Method |
|---|---|
| Ubuntu resolute | Package `llama.cpp-tools` (universe). The metapackage `llama.cpp` adds extra tools. |
| Debian trixie, Ubuntu noble | No package. Build from source. |

```
apt-cache policy llama.cpp-tools           # "Candidate: (none)" or no output: no package
```

### Package (Ubuntu resolute)

```
sudo apt install llama.cpp-tools
```

It installs `llama-cli`, `llama-server`, `llama-bench`, `llama-quantize` in `/usr/bin`.
It also installs the service `llama-server.service` with the settings file `/etc/default/llama-server`.
The package `libggml0-backend-vulkan` adds a Vulkan back end. It is not tested on ARM GPUs by this skill.

### Build from source

The build takes some minutes on a fast board, much longer on a small one. Do it as a normal user, not with `sudo`.

```
sudo apt install git cmake build-essential libssl-dev
git clone --depth 1 https://github.com/ggml-org/llama.cpp ~/llama.cpp
cmake -S ~/llama.cpp -B ~/llama.cpp/build
cmake --build ~/llama.cpp/build --config Release -j 4 --target llama-cli llama-server llama-bench
ls ~/llama.cpp/build/bin/
```

- The programs are in `~/llama.cpp/build/bin/`. Call them with the full path.
- On a board with little RAM, use `-j 2`.
- GPU back ends (Vulkan and others) need more packages and options. Read the upstream build page first:
  https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md. This skill tested the CPU build only.

## 2. Model files (GGUF)

llama.cpp reads one `.gguf` file for each model. The quantization is in the file name.

| Name part | Meaning |
|---|---|
| `Q4_K_M` | 4-bit. The standard choice. |
| `Q8_0` | 8-bit. Larger and slower, a little better. |
| `f16` | Not quantized. Largest. Do not use it on a board. |

Rule: file size plus 1 to 2 GB must be below the available RAM (`free -h`).

Download with the built-in option. `-hf <user>/<model>` takes the `Q4_K_M` file of that repository on huggingface.co.
Add `:Q8_0` to the name for another quantization. Ask the user before a download of many GB.

```
llama-cli -hf ggml-org/gemma-3-1b-it-GGUF -st -p "Say hello."
```

Or give a file that is on the disk: `-m /path/to/model.gguf`.

## 3. Run

```
llama-cli -m /path/to/model.gguf -t 4 -c 4096 -st -p "Say hello."
llama-bench -m /path/to/model.gguf
```

| Option | Use |
|---|---|
| `-m <file>` | Model file. |
| `-t <n>` | CPU threads. Use the number of fast cores. |
| `-c <n>` | Context size in tokens. `0` takes the value of the model, which can need much RAM. Set it. |
| `-n <n>` | Maximum number of tokens in the answer. |
| `-ngl <n>` | Layers on the GPU. Only with a GPU build. |
| `-sys <text>` | System prompt. |
| `-st` | Exit after one answer. Without it, `llama-cli` stays in chat mode and waits for input. |

Options change between versions. Check `llama-cli --help` and `llama-server --help` of the installed version.

### Fast and slow cores

Boards such as RK3588 have 4 fast and 4 slow cores. Slow cores in the thread set make the run slower.

```
lscpu -e=CPU,MAXMHZ                        # the fast cores have the highest MAXMHZ
taskset -c 4-7 llama-cli -m /path/to/model.gguf -t 4 -c 4096 -st -p "Say hello."
```

`4-7` is an example. Take the CPU numbers from the `lscpu` output.

## 4. llama-server

`llama-server` gives an OpenAI-compatible API and a small chat page on one port.

```
llama-server -m /path/to/model.gguf -t 4 -c 8192 --host 127.0.0.1 --port 8080
curl -s http://127.0.0.1:8080/v1/models
```

- Default bind address is `127.0.0.1`. The default port differs between versions (8080 or 9931): always set `--port`.
- The chat page is `http://127.0.0.1:8080` with the command above.
- The server has no login by default. `--host 0.0.0.0` opens it to the network: ask the user first.
  For network use, set a key with `--api-key-file <file>`. Create the file with mode 600. Do not use `--api-key` on the command line.
- From another machine without an open port: `ssh -N -L 8080:127.0.0.1:8080 <user>@<board>`.

### As a service (Ubuntu resolute package)

The package service runs `/usr/bin/llama-server` as the user `_llama-server`. It reads `/etc/default/llama-server`.
The file has examples in comments. Set the model and the context there:

```
sudo sed -n '1,40p' /etc/default/llama-server
```

```
LLAMA_ARG_HF_REPO=ggml-org/gemma-3-1b-it-GGUF
LLAMA_ARG_CTX_SIZE=8192
```

```
sudo systemctl enable --now llama-server
systemctl is-active llama-server
journalctl -u llama-server -b --no-pager | tail -30
```

The service downloads the model on the first start to `/var/cache/llama-server`. Ask before that download.
The port is the default of that version: check `llama-server --help`, or set `LLAMA_ARG_PORT=8080` in the file.
A source build has no service file. Run it in a terminal, or write a unit:
`/usr/share/armbian-agent-skills/armbian-services/SKILL.md`.

## Sources

- https://github.com/ggml-org/llama.cpp (README: programs, model sources)
- https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md
- https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md
- `llama-cli --help`, `llama-server --help`, `/etc/default/llama-server`
