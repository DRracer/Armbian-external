# CAN bus for a printer host

Toolhead boards often use CAN. The host needs a CAN interface: a USB to CAN adapter, an MCU in
"USB to CAN bridge mode", or a CAN controller of the board.

```
ip -details link show type can
sudo dmesg | grep -iE 'can|gs_usb' | tail -20
```

Set up the interface by hand. The setting is lost at reboot. Klipper uses 1000000 bit/s and `txqueuelen 128` in its guide:

```
sudo ip link set can0 type can bitrate 1000000
sudo ip link set can0 txqueuelen 128
sudo ip link set can0 up
ip -details -statistics link show can0
```

- The bit rate must be the same on all nodes. It is set in the MCU firmware.
- Persistent setup: the Klipper guide uses `/etc/network/interfaces.d/can0` (ifupdown). Check `command -v ifup` first.
  Without ifupdown, use the network service of this machine: `/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.
- Find a new Klipper node (read-only). Use it only for nodes that Klipper does not use yet:

```
~/klippy-env/bin/python ~/klipper/scripts/canbus_query.py can0
```

- Put the result in `printer.cfg` as `canbus_uuid:` in the `[mcu]` section.
- Watch the traffic: package `can-utils`.

```
sudo apt install can-utils
candump can0
```

- The bus needs a 120 ohm resistor at each end. The Klipper guide gives about 60 ohm between CANH and CANL with power off.
- Guides: https://www.klipper3d.org/CANBUS.html, https://www.klipper3d.org/CANBUS_Troubleshooting.html.
