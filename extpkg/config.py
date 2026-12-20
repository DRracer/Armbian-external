"""Load and validate package configs.

mirror/<name>.yaml   built packages to download (apt, github, url)
build/<name>.yaml    packages to build from source (method build), with
                     optional build/<name>/patches and build/<name>/debian
"""

import glob
import os
import re

import yaml

from . import query

MIRROR_METHODS = ("apt", "github", "url")
BUILD_METHODS = ("build",)
METHODS = MIRROR_METHODS + BUILD_METHODS
# Runner of each build architecture. armhf: the arm64 runner, with a 32-bit
# container (PLATFORMS). Not all arm64 runners can run 32-bit code:
# tools/build-in-container.sh adds emulation only when necessary.
RUNNERS = {"amd64": "ubuntu-24.04", "arm64": "ubuntu-24.04-arm", "riscv64": "ubuntu-24.04-riscv",
           "armhf": "ubuntu-24.04-arm"}
# Container platform of an architecture that is not the architecture of its runner.
PLATFORMS = {"armhf": "linux/arm/v7"}
BUILD_ARCHES = tuple(RUNNERS)
# Releases that the runner of an architecture cannot run. Ubuntu needs RVA23
# on riscv64 from 25.10. The riscv64 runners do not have it: SIGILL.
NO_RUNNER = {("resolute", "riscv64")}
TARGETS = ("main", "utils", "desktop")
# Old configs: REPOSITORY=B (beta), S (stable), BS (both).
REPOSITORIES = ("stable", "beta")
ARCHES = ("amd64", "arm64", "armhf", "riscv64", "loong64", "i386")
# Used when the armbian/build checkout is not available: release -> architectures.
_ALL = ("arm64", "armhf", "riscv64", "amd64")
DEFAULT_RELEASES = {"bookworm": ("arm64", "armhf", "amd64"), "trixie": _ALL, "forky": _ALL,
                    "noble": _ALL, "resolute": _ALL}


class ConfigError(ValueError):
    pass


def _list(value):
    if value is None:
        return []
    if isinstance(value, str):
        return [value]
    return list(value)


def _check(pkg, path):
    def need(cond, msg):
        if not cond:
            raise ConfigError(f"{path}: {msg}")

    need(isinstance(pkg, dict), "not a mapping")
    allowed = {"name", "method", "source", "filter", "with_deps", "releases", "architectures",
               "target", "install", "verify", "repack", "assets", "exclude", "filename",
               "enabled", "notes", "keep", "include_debug", "skip", "depcheck",
               "packaging", "upstream", "revision", "build_depends", "repositories", "version"}
    unknown = set(pkg) - allowed
    need(not unknown, f"unknown keys: {sorted(unknown)}")
    need(pkg.get("name") == os.path.basename(path)[:-5], "name must match the file name")
    need(pkg.get("method") in METHODS, f"method must be one of {METHODS}")
    need(pkg.get("target", "main") in TARGETS, f"target must be one of {TARGETS}")
    arches = _list(pkg.get("architectures"))
    need(arches and all(a in ARCHES for a in arches), f"architectures must be from {ARCHES}")
    rel = pkg.get("releases")
    need(rel == "all" or (isinstance(rel, list) and rel), "releases must be 'all' or a list")
    need(isinstance(pkg.get("keep", 1), int) and pkg.get("keep", 1) >= 1, "keep must be a number >= 1")
    skip = pkg.get("skip", [])
    need(isinstance(skip, list) and all(isinstance(x, str) and x.count("/") == 1 for x in skip),
         "skip must be a list of release/arch")
    need(isinstance(pkg.get("depcheck", True), bool), "depcheck must be true or false")
    repos = pkg.get("repositories", list(REPOSITORIES))
    need(isinstance(repos, list) and repos and set(repos) <= set(REPOSITORIES),
         f"repositories must be a list from {REPOSITORIES}")
    if pkg["method"] == "build":
        _check_build(pkg, path, need)
        return
    need(not {"packaging", "upstream", "revision", "build_depends", "version"} & set(pkg),
         "packaging, upstream, revision, build_depends and version are for method build")
    src = pkg.get("source") or {}
    need(isinstance(src, dict) and src.get("url"), "source.url is required")
    if pkg["method"] == "apt":
        need(src.get("suite"), "source.suite is required for apt")
        need(pkg.get("filter"), "filter is required for apt")
        try:
            query.compile_query(pkg["filter"])
        except query.QueryError as e:
            raise ConfigError(f"{path}: filter: {e}") from e
    if pkg["method"] == "github":
        need("github.com/" in src["url"], "source.url must be a github.com repository")
    rp = pkg.get("repack")
    if rp is not None:
        need(isinstance(rp, dict) and rp.get("packages"), "repack.packages is required")


def _check_build(pkg, path, need):
    """method build: packaging and/or upstream; build/<name>/debian without packaging.
    Local source: no packaging and no upstream, build/<name>/ holds the code and debian/,
    version gives the version."""
    need("source" not in pkg, "method build uses packaging and upstream, not source")
    need(set(_list(pkg["architectures"])) <= set(BUILD_ARCHES),
         f"method build: architectures must be from {BUILD_ARCHES}")
    pk, up, ver = pkg.get("packaging"), pkg.get("upstream"), pkg.get("version")
    need(pk or up or ver, "method build needs packaging, upstream or both, or version for a local source")
    need(not ver or not (pk or up), "version is for a local source only: no packaging and no upstream")
    need(ver is None or (isinstance(ver, str) and re.fullmatch(r"[0-9][A-Za-z0-9.+~]*", ver)),
         "version must be a Debian version without a revision, for example 0.1.0")
    if pk:
        need(isinstance(pk, dict) and pk.get("url") and pk.get("suite") and pk.get("package"),
             "packaging needs url, suite and package")
    else:
        need(os.path.isfile(os.path.join(os.path.dirname(path), pkg["name"], "debian", "control")),
             f"without packaging, {pkg['name']}/debian/control is required")
    if up:
        need(isinstance(up, dict) and bool(up.get("url")) != bool(up.get("version_url")),
             "upstream needs url or version_url")
        need(not up.get("version_url") or set(up) == {"version_url"}, "upstream.version_url takes no other keys")
        rb = up.get("rebase")
        need(rb is None or (isinstance(rb, dict) and rb.get("url") and rb.get("ref")),
             "upstream.rebase needs url and ref")
        need(isinstance(up.get("submodules", False), bool), "upstream.submodules must be true or false")
        # YAML reads a bare off as false.
        need(up.get("bump", "pr") in ("pr", "releases", "off", False), "upstream.bump must be pr, releases or off")
        need(up.get("bump") != "releases" or "github.com/" in str(up.get("url", "")),
             "upstream.bump: releases needs a GitHub url")
        grp = up.get("bump_group")
        need(grp is None or (isinstance(grp, str) and re.fullmatch(r"[a-z0-9]+(?:[.-][a-z0-9]+)*", grp)
                             and not grp.endswith(".lock")),
             "upstream.bump_group must be a lower-case name, for example omarchy")
    rev = pkg.get("revision", 1)
    need(isinstance(rev, int) and rev >= 1, "revision must be a number >= 1")
    deps = pkg.get("build_depends", [])
    need(isinstance(deps, list) and all(isinstance(d, str) for d in deps), "build_depends must be a list of configs")
    for key in ("filter", "with_deps", "assets", "exclude", "filename", "repack"):
        need(key not in pkg, f"{key} is not for method build")


DEBUG_PATTERNS = ("*-dbg", "*-dbgsym")


def is_debug(package):
    """Debug symbol packages: not mirrored unless a config asks for them."""
    import fnmatch
    return any(fnmatch.fnmatchcase(package, p) for p in DEBUG_PATTERNS)


def repacked(pkg, package):
    """True when the config repacks this package. repack.packages entries are shell patterns."""
    import fnmatch
    rp = pkg.get("repack")
    return bool(rp) and any(fnmatch.fnmatchcase(package, p) for p in _list(rp["packages"]))


def load_one(path):
    with open(path) as f:
        pkg = yaml.safe_load(f)
    _check(pkg, path)
    pkg.setdefault("target", "main")
    pkg.setdefault("enabled", True)
    pkg.setdefault("include_debug", False)
    pkg.setdefault("repositories", list(REPOSITORIES))
    pkg.setdefault("verify", {})
    pkg["verify"].setdefault("signature", True)   # apt: InRelease must verify
    pkg["verify"].setdefault("checksums", True)   # apt: deb SHA256 must match the index
    pkg["install"] = _list(pkg.get("install"))
    pkg["architectures"] = _list(pkg.get("architectures"))
    for key in ("source", "packaging"):
        if key in pkg:
            pkg[key]["components"] = _list(pkg[key].get("components"))
    return pkg


def load_all(directory, names=None):
    """Configs of one directory. mirror/ takes apt, github, url; build/ takes build."""
    kind = os.path.basename(os.path.normpath(directory))
    allowed = {"mirror": MIRROR_METHODS, "build": BUILD_METHODS}.get(kind, METHODS)
    pkgs = []
    for path in sorted(glob.glob(os.path.join(directory, "*.yaml"))):
        name = os.path.basename(path)[:-5]
        if names and name not in names:
            continue
        pkg = load_one(path)
        if pkg["method"] not in allowed:
            raise ConfigError(f"{path}: method {pkg['method']} does not belong in {kind}/")
        pkgs.append(pkg)
    _check_build_depends(directory, pkgs)
    if names:
        missing = set(names) - {p["name"] for p in pkgs}
        if missing:
            raise ConfigError(f"unknown packages: {sorted(missing)}")
    return pkgs


def with_build_depends(directory, names):
    """names and the build_depends of their build configs, two levels deep.
    A build needs the plan entries of its dependencies."""
    out = list(names)
    todo = list(names)
    while todo:
        path = os.path.join(directory, f"{todo.pop()}.yaml")
        if not os.path.exists(path):
            continue
        with open(path) as f:
            pkg = yaml.safe_load(f) or {}
        for dep in pkg.get("build_depends", []) if isinstance(pkg, dict) else []:
            if dep not in out:
                out.append(dep)
                todo.append(dep)
    return out


def _check_build_depends(directory, pkgs):
    """build_depends: other build configs, two levels deep. The Build workflow has
    three stages: base (dependencies of dependencies), deps, build."""
    for pkg in pkgs:
        for dep in pkg.get("build_depends", []):
            d = _build_dep(directory, pkg["name"], dep)
            for dep2 in d.get("build_depends", []):
                if _build_dep(directory, dep, dep2).get("build_depends"):
                    raise ConfigError(f"{pkg['name']}: build_depends: {dep} -> {dep2}: "
                                      f"{dep2} must be a build config without build_depends (two levels at most)")


def _build_dep(directory, name, dep):
    path = os.path.join(directory, f"{dep}.yaml")
    if not os.path.exists(path):
        raise ConfigError(f"{name}: build_depends: no config {dep}")
    d = load_one(path)
    if d["method"] != "build":
        raise ConfigError(f"{name}: build_depends: {dep} must be a build config")
    return d


def supported_releases(build_dir):
    """{release: architectures} of the releases whose config/distributions/<rel>/support
    is not 'eos'. The architectures come from config/distributions/<rel>/architectures."""
    if not build_dir:
        return dict(DEFAULT_RELEASES)
    out = {}
    for support in sorted(glob.glob(os.path.join(build_dir, "config/distributions/*/support"))):
        with open(support) as f:
            if f.read().strip() == "eos":
                continue
        rel_dir = os.path.dirname(support)
        with open(os.path.join(rel_dir, "architectures")) as f:
            out[os.path.basename(rel_dir)] = tuple(a.strip() for a in f.read().split(",") if a.strip())
    if not out:
        raise ConfigError(f"no supported releases found under {build_dir}")
    return out


def expand(pkg, releases_all):
    """Yield (release, arch) for one package.

    releases_all: a list of releases, or {release: architectures}. With the
    mapping, an architecture that Armbian does not build for a release is
    left out (bookworm has no riscv64)."""
    releases = list(releases_all) if pkg["releases"] == "all" else pkg["releases"]
    arches = releases_all if isinstance(releases_all, dict) else {}
    skip = set(pkg.get("skip", []))
    for arch in pkg["architectures"]:
        for rel in releases:
            if rel in arches and arch not in arches[rel]:
                continue
            if f"{rel}/{arch}" not in skip:
                yield rel, arch


def first_arch(pkg, release):
    """The architecture that builds the _all.deb files of a release."""
    return next((a for a in pkg.get("architectures") or []
                 if f"{release}/{a}" not in pkg.get("skip", []) and (release, a) not in NO_RUNNER), None)


def component_dir(pkg, release):
    """Output directory inside debs/ or debs-beta/. Matches incoming/external."""
    if pkg["target"] == "main":
        return ""
    return f"extra/{release}-{pkg['target']}"
