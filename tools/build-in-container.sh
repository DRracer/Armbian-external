#!/bin/sh
# Run one extpkg build in a container of the release.
# The job has no "container:": the runner's node (JavaScript actions) needs
# glibc 2.38 on riscv64, but jammy and bookworm have older glibc.
# Usage: [PLATFORM=<platform>] build-in-container.sh <image> <extpkg build arguments>
# PLATFORM: container platform of an architecture that is not the architecture
# of the runner, for example linux/arm/v7 (armhf) on arm64.
set -eu
image=$1; shift
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
platform=${PLATFORM:-}
# linux32: uname -m gives armv8l, not aarch64, as on the Debian armhf builders.
# qemu-user cannot set it, but it gives armv7l.
personality=
if [ -n "$platform" ]; then
	# Try the container without emulation first. A binfmt handler also takes
	# 32-bit binaries that the CPU can run, so install it only when necessary.
	# The arm64 runners are not all the same: some run 32-bit code, some do not.
	grep -m1 "^CPU part" /proc/cpuinfo || true
	docker pull -q --platform "$platform" "$image" >/dev/null
	if err=$(docker run --rm --platform "$platform" "$image" setarch linux32 uname -m 2>&1); then
		echo "$platform: runs without emulation, uname -m: $err"
		personality="setarch linux32"
	else
		echo "$platform: the runner cannot run the container: $err"
		echo "$platform: use qemu-user-static. The build is much slower."
		sudo apt-get update -qq
		sudo apt-get install -y -qq qemu-user-static >/dev/null
		# On an arm64 host the package has no handler for 32-bit ARM: it expects
		# the CPU to run it. Register one. F: the container needs no qemu binary.
		[ -e /proc/sys/fs/binfmt_misc/qemu-arm ] || printf '%s' ':qemu-arm:M::\x7fELF\x01\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x28\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff:/usr/bin/qemu-arm-static:F' |
			sudo tee /proc/sys/fs/binfmt_misc/register >/dev/null
		cat /proc/sys/fs/binfmt_misc/qemu-arm
		docker run --rm --platform "$platform" "$image" uname -m
	fi
fi
exec docker run --rm ${platform:+--platform "$platform"} -v "$PWD:/work" -w /work \
	-v "$summary:/summary.md" -e GITHUB_STEP_SUMMARY=/summary.md -e GITHUB_ACTIONS \
	-e HOST_IDS="$(id -u):$(id -g)" -e DEBIAN_FRONTEND=noninteractive \
	"$image" $personality sh -euc '
	# Give the files back to the runner user: the next checkout cleans the workspace.
	# Not chown -R: with qemu-user, the chown -R of uutils (Ubuntu 25.10 and later)
	# cannot read the directories of the runner (EOVERFLOW). find can.
	trap "find /work -exec chown -h \"\$HOST_IDS\" {} +" EXIT
	apt-get update -qq
	apt-get install -y -qq --no-install-recommends python3 python3-yaml git ca-certificates \
		dpkg-dev build-essential fakeroot patch xz-utils
	git config --global --add safe.directory "*"
	python3 -m extpkg build "$@"' sh "$@"
