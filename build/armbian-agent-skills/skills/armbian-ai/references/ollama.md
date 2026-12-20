# Ollama: service settings and model storage

Read this to change the context length, the bind address or the model folder of the Ollama service.
Root: run `sudo -n true` first. If it fails, show the commands and ask the user to run them.

## Service settings

Settings are environment variables of the service. `ollama serve --help` lists them all.
Write one drop-in file for each setting. Example: context length 16384 tokens.

```
sudo mkdir -p /etc/systemd/system/ollama.service.d
printf '[Service]\nEnvironment="OLLAMA_CONTEXT_LENGTH=16384"\n' | sudo tee /etc/systemd/system/ollama.service.d/context.conf
sudo systemctl daemon-reload
sudo systemctl restart ollama
systemctl show ollama -p Environment
```

| Variable | Use |
|---|---|
| `OLLAMA_CONTEXT_LENGTH` | Default context in tokens. Without a GPU the default is about 4096. |
| `OLLAMA_KEEP_ALIVE` | Time a model stays in RAM after a request. Default `5m`. `0` unloads at once. |
| `OLLAMA_MODELS` | Folder of the models. |
| `OLLAMA_HOST` | Bind address and port. Default `127.0.0.1:11434`. `0.0.0.0:11434` serves all interfaces: no login, ask the user first. |
| `OLLAMA_NUM_PARALLEL` | Parallel requests for each model. More requests need more RAM. |

## Move the models

Use a folder on a Linux file system (ext4, btrfs, xfs). The user `ollama` must be able to read each parent folder.
The example uses `/mnt/data/ollama`. Use the real mount point.

```
sudo systemctl stop ollama
sudo mkdir -p /mnt/data/ollama
sudo cp -a /usr/share/ollama/.ollama/models /mnt/data/ollama/
sudo chown -R ollama:ollama /mnt/data/ollama
sudo mkdir -p /etc/systemd/system/ollama.service.d
printf '[Service]\nEnvironment="OLLAMA_MODELS=/mnt/data/ollama/models"\n' | sudo tee /etc/systemd/system/ollama.service.d/models.conf
sudo systemctl daemon-reload
sudo systemctl start ollama
systemctl show ollama -p Environment       # must contain OLLAMA_MODELS=/mnt/data/ollama/models
ollama list                                # the same models as before
```

Only when the service shows the new path and `ollama list` is correct: ask the user, then remove `/usr/share/ollama/.ollama/models`.
Without the new path in the service, Ollama still uses the old folder: do not remove it.
The disk must be mounted before the service starts. Disk and mount help: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.

## Remove a setting

```
ls /etc/systemd/system/ollama.service.d/
sudo rm /etc/systemd/system/ollama.service.d/context.conf
sudo systemctl daemon-reload
sudo systemctl restart ollama
```

## Sources

- https://docs.ollama.com/faq (environment variables, model folder, network)
- https://docs.ollama.com/linux (service, update, uninstall)
- `ollama serve --help`, `man systemd.unit` (drop-in files)
