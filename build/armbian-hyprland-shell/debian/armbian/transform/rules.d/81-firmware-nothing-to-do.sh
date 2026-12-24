# fwupdmgr update exits 2 when no device has an update.
# set -e then shows "Failed" for a normal result.
. "$TRANSFORM_LIB"

replace bin/omarchy-update-firmware 'run_as_root fwupdmgr update' 'run_as_root fwupdmgr update || [[ $? == 2 ]]' 1
