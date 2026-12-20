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
emulated=
# tonistiigi/binfmt:qemu-v10.2.3
BINFMT_IMAGE=tonistiigi/binfmt@sha256:400a4873b838d1b89194d982c45e5fb3cda4593fbfd7e08a02e76b03b21166f0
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
		echo "$platform: use qemu-user. The build is much slower."
		emulated=1
		# Not the qemu-user-static of the runner (8.2): it has no openat2, and the
		# GNU tar of resolute fails with ENOSYS. qemu 10.2 of docker/setup-qemu-action.
		# The image registers qemu-arm with flag F: the container needs no qemu binary.
		[ -e /proc/sys/fs/binfmt_misc/qemu-arm ] ||
			docker run --rm --privileged "$BINFMT_IMAGE" --install arm
		cat /proc/sys/fs/binfmt_misc/qemu-arm
		docker run --rm --platform "$platform" "$image" uname -m
	fi
fi
exec docker run --rm ${platform:+--platform "$platform"} -v "$PWD:/work" -w /work \
	-v "$summary:/summary.md" -e GITHUB_STEP_SUMMARY=/summary.md -e GITHUB_ACTIONS \
	-e HOST_IDS="$(id -u):$(id -g)" -e DEBIAN_FRONTEND=noninteractive -e EMULATED="$emulated" \
	"$image" $personality sh -euc '
	# Give the files back to the runner user: the next checkout cleans the workspace.
	# Not chown -R: with qemu-user, the chown -R of uutils (Ubuntu 25.10 and later)
	# cannot read the directories of the runner (EOVERFLOW). find can.
	trap "find /work -exec chown -h \"\$HOST_IDS\" {} +" EXIT
	apt-get update -qq
	apt-get install -y -qq --no-install-recommends python3 python3-yaml git ca-certificates \
		dpkg-dev build-essential fakeroot patch xz-utils gpgv
	# The same problem stops chmod -R in dpkg-source and in dh_installdocs.
	# Use the GNU coreutils. Not with coreutils-from-gnu: build-essential
	# depends on coreutils-from-uutils, and the next apt-get install puts
	# uutils back. Links in /usr/local/bin: it is before /usr/bin in PATH,
	# and apt does not change it.
	if [ -n "$EMULATED" ] && dpkg -s gnu-coreutils >/dev/null 2>&1; then
		for f in $(dpkg -L gnu-coreutils | grep "^/usr/bin/gnu"); do
			ln -sf "$f" "/usr/local/bin/${f#/usr/bin/gnu}"
		done
		chmod --version | grep -q GNU
	fi
	git config --global --add safe.directory "*"
	python3 -m extpkg build "$@"' sh "$@"
