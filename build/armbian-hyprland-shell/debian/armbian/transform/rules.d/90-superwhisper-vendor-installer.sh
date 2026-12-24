# Superwhisper is proprietary: only the vendor channel may distribute it. Use
# the official installer (per user, in ~/.local) instead of superwhisper-bin.
# deps.map recommends its dependencies, so the installer needs no sudo.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-dictation-superwhisper 'omarchy-pkg-add superwhisper-bin
bash /usr/share/superwhisper/setup-user
' 'curl -fsSL https://tux.superwhisper.com/install.sh | sh
' 1
replace bin/omarchy-remove-dictation-superwhisper 'omarchy-pkg-drop superwhisper-bin
' 'uninstaller="$data_home/superwhisper/app/current/uninstall.sh"
[[ ! -x $uninstaller ]] || "$uninstaller"
' 1
# Upstream preinstalls the package. Here first run installs it, but only when
# the installer's apt dependencies are present: first run cannot ask for sudo.
# A failed step makes first run repeat at every login.
replace install/user/first-run/superwhisper.sh 'omarchy-pkg-present superwhisper-bin && ' \
	'omarchy-pkg-present $(awk '"'"'$1 == "superwhisper-bin" && $2 !~ /^source:/ { print $2 }'"'"' /usr/share/armbian-hyprland-shell/deps.map) && ' 1
replace default/omarchy/omarchy-menu.jsonc 'omarchy-pkg-present superwhisper-bin' 'omarchy-cmd-present superwhisper' 2
replace migrations/1797249403.sh 'omarchy-pkg-present superwhisper-bin || exit 0' 'omarchy-cmd-present superwhisper || exit 0' 1
