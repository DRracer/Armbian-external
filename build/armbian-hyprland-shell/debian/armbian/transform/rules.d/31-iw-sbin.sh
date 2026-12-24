# Debian installs iw in /usr/sbin, Arch in /usr/bin.
. "$TRANSFORM_LIB"

replace bin/omarchy-network-speedtest '/usr/bin/iw' '/usr/sbin/iw' 2
replace etc/sudoers.d/omarchy-network-speedtest '/usr/bin/iw' '/usr/sbin/iw' 1
