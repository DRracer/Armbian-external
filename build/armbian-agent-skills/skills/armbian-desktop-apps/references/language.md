# Language, locale and time zone on Armbian

Not loaded by default. The `armbian-desktop-apps` skill links this page.
Root commands start with `sudo`. Run `sudo -n true` first. If it fails, show the
command and ask the user to run it.

## Language, locale and translations

```
localectl status
cat /etc/default/locale
locale -a
```

Armbian sets `LANG`, `LANGUAGE` and often `LC_MESSAGES` in `/etc/default/locale`.
Generate the locale first. The method differs:

| Release | Generate `de_DE.UTF-8` |
|---|---|
| Debian trixie | Uncomment the line in `/etc/locale.gen`, then run `sudo locale-gen`. `locale-gen` ignores arguments. |
| Ubuntu noble, resolute | `sudo locale-gen de_DE.UTF-8` |

Debian example:

```
sudo sed -i 's/^# *\(de_DE.UTF-8 UTF-8\)/\1/' /etc/locale.gen
sudo locale-gen
```

Set the system language and install the desktop translations:

```
sudo update-locale LANG=de_DE.UTF-8 LANGUAGE=de_DE.UTF-8 LC_MESSAGES=de_DE.UTF-8
sudo armbian-config --api module_desktops translations
```

- `module_desktops translations` reads `LANG` from `/etc/default/locale`. It installs the
  translations of that language and removes preloaded translations of other languages.
- The new language applies after the next login. Ask before a logout.
- GNOME and KDE also have a per-user language in their settings. It overrides the system value.
- The interactive `armbian-config` menu has "Localisation" items (time zone, locales, keyboard).

## Time zone

```
timedatectl status
timedatectl list-timezones | grep -i <city>
sudo timedatectl set-timezone Europe/Berlin
```

Time sync and NTP: use the `armbian-network` skill,
`/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.

## Sources

- Armbian documentation: `config/localisation.md`, see `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Debian locales: https://wiki.debian.org/Locale
