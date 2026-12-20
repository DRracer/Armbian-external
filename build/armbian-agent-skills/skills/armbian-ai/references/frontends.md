# Web chat page for a local model: Open WebUI

Read this to give the user a chat page in the browser for Ollama on the same machine.
Open WebUI is not a Debian or Ubuntu package. Upstream documents a Docker image for amd64 and arm64.

## Before you start

- Docker must work. Install it with armbian-config: `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
- Ollama must answer: `curl -s http://127.0.0.1:11434/api/version`.
- The image is a download. Tag `slim` is about 0.3 GB. Tag `main` is about 1.6 GB. Ask first.
- Open WebUI needs RAM too (about 0.3 GB idle for `slim`, per upstream). Count it on a 4 GB board.

| Tag | Use |
|---|---|
| `slim` | Chat with Ollama. Small. Use this on a board. |
| `main` | Also has its own models for speech and document search. Large. |

## Start it

Ollama listens on `127.0.0.1` only. A container on the default Docker network cannot reach that address.
The upstream fix is the host network. The page is then on port 8080 of the machine, on all interfaces.
It has a login. Tell the user that the page is reachable from the LAN.

Keep the session key in a file that only root can read. Do not put it on the command line.

```
sudo install -d -m 700 /etc/open-webui
sudo sh -c 'umask 077; printf "WEBUI_SECRET_KEY=%s\n" "$(openssl rand -hex 32)" > /etc/open-webui/env'
sudo docker run -d --name open-webui --network=host --restart always \
  --env-file /etc/open-webui/env -e HOST=127.0.0.1 \
  -e OLLAMA_BASE_URL=http://127.0.0.1:11434 \
  -v open-webui:/app/backend/data \
  ghcr.io/open-webui/open-webui:slim
```

Check the result:

```
sudo docker ps --filter name=open-webui      # ready when STATUS shows "(healthy)"
sudo docker logs --tail 30 open-webui       # errors
sudo ss -tlnp | grep 8080                   # must show 127.0.0.1:8080
```

The first account that someone creates is the administrator. For that reason the first start listens on this machine only (`HOST=127.0.0.1`).

1. The user opens `http://127.0.0.1:8080` on the machine and creates the account.
   From another computer: `ssh -L 8080:127.0.0.1:8080 <user>@<ip-of-the-machine>`, then the same address there.
2. After the account exists, ask the user. Then create the container again with the same command without `-e HOST=127.0.0.1`:
   `sudo docker rm -f open-webui`, then `docker run`. The account stays in the volume.
3. Then the page is at `http://<ip-of-the-machine>:8080`.

- Port 8080 is a common port. If `ss` shows another service on it before the start, stop and ask the user.
- Chats, users and settings are in the Docker volume `open-webui`.
- For access from outside the LAN, use a VPN or a reverse proxy with TLS:
  `/usr/share/armbian-agent-skills/armbian-web/SKILL.md`. Firewall:
  `/usr/share/armbian-agent-skills/armbian-security/references/firewall.md`.

## Update

The volume and the key file stay.

```
sudo docker pull ghcr.io/open-webui/open-webui:slim
sudo docker rm -f open-webui
```

Then run the `docker run` command from "Start it" again, with the binding that the container had.
Check it before `docker rm`: `sudo docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' open-webui | grep '^HOST='`.
`HOST=127.0.0.1`: run the command as it is. No `HOST` line: LAN access is on, run it without `-e HOST=127.0.0.1`.

## Remove

`sudo docker rm -f open-webui` removes the container. The chats stay in the volume.
`sudo docker volume rm open-webui` deletes all chats and accounts. Ask first.

## Problems

| Symptom | Cause |
|---|---|
| No models in the page | Open WebUI does not reach Ollama. Check `OLLAMA_BASE_URL` and `curl -s http://127.0.0.1:11434/api/tags`. |
| Long answers stop with an error | The model is slow. Open WebUI waits 5 minutes for Ollama by default. Take a smaller model. |
| `exec format error` | No image for this CPU. Open WebUI has amd64 and arm64 images only. |
| Container restarts again and again | Read `sudo docker logs open-webui`. Check the RAM with `free -h`. |

## Sources

- https://docs.openwebui.com (quick start, image tags, environment variables)
- https://github.com/open-webui/open-webui/blob/main/TROUBLESHOOTING.md (connection to Ollama, host network)
