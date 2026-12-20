# Network shares and read-only root

Shares open files to the network. Bind them to the local network only.
Firewall rules: see `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

## NFS client

```
sudo armbian-config --api module_nfs install        # installs nfs-common
showmount -e <server>                               # exports of a server
sudo mkdir -p /mnt/nfs
sudo mount -t nfs <server>:/export/path /mnt/nfs
```

`module_nfs servers` scans the network and opens dialog boxes: the user runs it in a terminal.

fstab line (mount at first access, do not block the boot):

```
<server>:/export/path  /mnt/nfs  nfs  defaults,nofail,_netdev,x-systemd.automount  0  0
```

## NFS server

`module_nfsd install` opens dialog boxes. Without a terminal, use the packages and the same export file:

```
sudo apt install nfs-kernel-server
sudo mkdir -p /etc/exports.d                        # the package does not make it
echo '/srv/share 192.168.1.0/24(rw,sync,no_subtree_check)' | sudo tee -a /etc/exports.d/armbian.exports
sudo mkdir -p /srv/share
sudo exportfs -ra
sudo exportfs -v                                    # active exports
```

The file name in `/etc/exports.d/` must end with `.exports`. Replace the network with the user's network.
`armbian-config` stores its exports in `/etc/exports.d/armbian.exports`.
Status: `sudo armbian-config --api module_nfsd status` (exit code 0: installed).

## Samba (SMB) server

```
sudo armbian-config --api module_samba install      # package samba, default /etc/samba/smb.conf
sudo armbian-config --api module_samba status
```

`module_samba default` and `module_samba configure` copy the package default over `/etc/samba/smb.conf`.
They delete the user's shares. Ask first, keep a backup.

Add a share at the end of `/etc/samba/smb.conf`:

```
[share]
   path = /srv/share
   read only = no
   valid users = <user>
```

Then:

```
sudo mkdir -p /srv/share
sudo chown <user>: /srv/share     # the Samba user must be able to write
testparm -s                       # checks the configuration
sudo smbpasswd -a <user>          # Samba password; the user types it
sudo systemctl restart smbd
```

Service control: `module_samba start`, `stop`, `enable`, `disable`.

## Mount an SMB share

Package `cifs-utils`. Keep the password in a file that only root reads:

```
sudo install -m 600 /dev/null /root/.smb-credentials
# the user writes two lines in it: username=<user> and password=<password>
```

fstab line:

```
//<server>/<share>  /mnt/smb  cifs  credentials=/root/.smb-credentials,uid=1000,gid=1000,nofail,_netdev,x-systemd.automount  0  0
```

## Read-only root (overlayroot)

All writes go to RAM. A reboot drops them. This protects SD cards and kiosk systems.

```
sudo armbian-config --api module_overlayfs install   # package overlayroot, /etc/overlayroot.conf
sudo armbian-config --api module_overlayfs status    # exit code 0: active
sudo armbian-config --api module_overlayfs remove
```

- `install` and `remove` ask for a reboot in a dialog box. The change needs a reboot. Ask first.
- To change files on the real root while overlayroot is active: `sudo overlayroot-chroot`.
- Docker does not work on an overlay root: its storage cannot be on overlay.
  Move Docker storage to another disk, or do not use overlayroot.
- Updates on an overlay root are lost at reboot. Remove overlayroot, update, then install it again.

## Sources

- Armbian: `config/storage.md` (NFS, Read Only FS), `software/samba.md`
- Man pages: `man exports`, `man nfs`, `man smb.conf`, `man mount.cifs`, `man overlayroot-chroot`
- Debian wiki: https://wiki.debian.org/NFSServerSetup, https://wiki.debian.org/Samba
- Samba: https://www.samba.org/samba/docs/
