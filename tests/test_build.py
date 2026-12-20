import json
import os
import shutil
import subprocess
import tempfile
import unittest

import yaml

from extpkg import builder, config, net, pipeline, source

DSC = "https://deb.debian.org/debian/pool/main/f/fastfetch/fastfetch_2.69.0+dfsg-1.dsc"


def build_deb(path, package, version, arch="amd64"):
    with tempfile.TemporaryDirectory() as tmp:
        os.makedirs(f"{tmp}/DEBIAN")
        with open(f"{tmp}/DEBIAN/control", "w") as fh:
            fh.write(f"Package: {package}\nVersion: {version}\nArchitecture: {arch}\n"
                     "Maintainer: test <test@example.com>\nDescription: test\n")
        subprocess.run(["dpkg-deb", "--root-owner-group", "-b", tmp, path], check=True, capture_output=True)


class Version(unittest.TestCase):
    def test_tag(self):
        self.assertEqual(source.tag_version("2.70.0"), "2.70.0")
        self.assertEqual(source.tag_version("v1.2.3"), "1.2.3")
        self.assertEqual(source.tag_version("mesa-26.0.1"), "26.0.1")
        self.assertEqual(source.tag_version("1.0-rc1"), "1.0~rc1")

    def test_packaging_only(self):
        self.assertEqual(source.version({}, "noble", "2.69.0+dfsg-1"), "2.69.0+dfsg-1+armbian1~noble")

    def test_upstream_on_packaging(self):
        up = {"version": "2.70.0"}
        self.assertEqual(source.version({"revision": 2}, "trixie", "2.69.0+dfsg-1", up), "2.70.0-1+armbian2~trixie")
        self.assertEqual(source.version({}, "noble", "1:26.0.8-1ubuntu0.3", {"version": "27.0.0~git2611031200.abc"}),
                         "1:27.0.0~git2611031200.abc-1ubuntu0.3+armbian1~noble")

    def test_url_version(self):
        self.assertEqual(source.url_version("1.0.70\n"), "1.0.70")
        self.assertEqual(source.url_version("v2.1.311"), "2.1.311")
        with self.assertRaises(net.FetchError):
            source.url_version("<html>")

    def test_local_packaging(self):
        self.assertEqual(source.version({}, "sid", None, {"version": "1.0"}), "1.0-0+armbian1~sid")

    def test_local_source(self):
        self.assertEqual(source.version({"version": "0.1.0", "revision": 2}, "trixie"), "0.1.0+armbian2~trixie")


class Config(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir)

    def load(self, doc):
        path = os.path.join(self.dir, f"{doc['name']}.yaml")
        with open(path, "w") as f:
            yaml.safe_dump(doc, f)
        return config.load_one(path)

    def base(self, **kw):
        return {"name": "x", "method": "build", "releases": "all", "architectures": ["arm64"], **kw}

    def test_packaging(self):
        pkg = self.load(self.base(packaging={"url": "https://deb.debian.org/debian", "suite": "sid", "package": "x"}))
        self.assertEqual(pkg["packaging"]["components"], [])

    def test_needs_packaging_or_local_debian(self):
        with self.assertRaises(config.ConfigError):
            self.load(self.base(upstream={"url": "https://example.com/x.git", "ref": "v1"}))
        os.makedirs(os.path.join(self.dir, "x", "debian"))
        open(os.path.join(self.dir, "x", "debian", "control"), "w").close()
        self.load(self.base(upstream={"url": "https://example.com/x.git", "ref": "v1"}))

    def test_local_source(self):
        with self.assertRaises(config.ConfigError):
            self.load(self.base(version="0.1.0"))
        os.makedirs(os.path.join(self.dir, "x", "debian"))
        open(os.path.join(self.dir, "x", "debian", "control"), "w").close()
        self.load(self.base(version="0.1.0"))
        for bad in ({"version": "0.1.0-1"}, {"version": "v1"}, {"version": 1},
                    {"version": "1.0", "upstream": {"url": "https://example.com/x.git"}}):
            with self.subTest(bad=bad), self.assertRaises(config.ConfigError):
                self.load(self.base(**bad))
        pkg = self.load(self.base(version="0.1.0"))
        cand = source.resolve(pkg, "trixie", "arm64", None, self.dir)[0]
        self.assertEqual((cand["url"], cand["build"]["version"]), ("build/x", "0.1.0+armbian1~trixie"))

    def test_rejects(self):
        pk = {"url": "https://deb.debian.org/debian", "suite": "sid", "package": "x"}
        for bad in ({"architectures": ["i386"]}, {"filter": "Name (% x)"}, {"source": {"url": "u"}},
                    {"repositories": ["testing"]}, {"repositories": []},
                    {"upstream": {"url": "u", "rebase": {"url": "v"}}}, {"upstream": {"url": "u", "submodules": "yes"}},
                    {"revision": 0}):
            with self.subTest(bad=bad), self.assertRaises(config.ConfigError):
                self.load({**self.base(packaging=pk), **bad})

    def test_version_url(self):
        os.makedirs(os.path.join(self.dir, "x", "debian"))
        open(os.path.join(self.dir, "x", "debian", "control"), "w").close()
        self.load(self.base(upstream={"version_url": "https://example.com/stable"}))
        for bad in ({"version_url": "u", "url": "v"}, {"version_url": "u", "ref": "v1"}):
            with self.subTest(bad=bad), self.assertRaises(config.ConfigError):
                self.load(self.base(upstream=bad))

    def test_build_arches(self):
        self.load(self.base(architectures=["amd64", "arm64", "riscv64", "armhf"],
                            upstream={"url": "https://example.com/x.git"}, packaging={"url": "u", "suite": "sid", "package": "x"}))
        self.assertEqual(config.RUNNERS["riscv64"], "ubuntu-24.04-riscv")
        # armhf: a 32-bit container on the arm64 runner.
        with self.assertRaises(config.ConfigError):
            self.load(self.base(architectures=["i386"]))

    def test_no_runner_skips(self):
        pkg = self.load(self.base(architectures=["riscv64"], releases=["resolute"],
                                  upstream={"url": "https://example.com/x.git"},
                                  packaging={"url": "u", "suite": "sid", "package": "x"}))
        entries = pipeline.plan([pkg], ["resolute"], os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "keys"))["entries"]
        self.assertEqual([e["skip"] for e in entries], ["no riscv64 runner can run resolute"])

    def test_release_arches(self):
        pkg = {"releases": "all", "architectures": ["amd64", "riscv64"]}
        rels = {"bookworm": ("arm64", "armhf", "amd64"), "trixie": ("amd64", "riscv64")}
        self.assertEqual(sorted(config.expand(pkg, rels)),
                         [("bookworm", "amd64"), ("trixie", "amd64"), ("trixie", "riscv64")])
        self.assertEqual(len(list(config.expand(pkg, list(rels)))), 4)
        build = os.path.join(self.dir, "b", "config", "distributions")
        for rel, sup, arches in (("bookworm", "csc", "arm64,armhf,amd64"), ("sid", "csc", "amd64,loong64\n"),
                                 ("buster", "eos", "amd64")):
            os.makedirs(os.path.join(build, rel))
            open(os.path.join(build, rel, "support"), "w").write(sup)
            open(os.path.join(build, rel, "architectures"), "w").write(arches)
        self.assertEqual(config.supported_releases(os.path.join(self.dir, "b")),
                         {"bookworm": ("arm64", "armhf", "amd64"), "sid": ("amd64", "loong64")})

    def test_mirror_rejects_build_keys(self):
        with self.assertRaises(config.ConfigError):
            self.load({"name": "x", "method": "github", "source": {"url": "https://github.com/a/b"},
                       "releases": "all", "architectures": ["arm64"], "revision": 2})

    def test_local_hash(self):
        pkg = {"name": "x"}
        self.assertEqual(source.local_hash(pkg, self.dir), "")
        os.makedirs(os.path.join(self.dir, "x", "patches"))
        with open(os.path.join(self.dir, "x", "patches", "series"), "w") as f:
            f.write("a.patch\n")
        h1 = source.local_hash(pkg, self.dir)
        with open(os.path.join(self.dir, "x", "patches", "series"), "w") as f:
            f.write("b.patch\n")
        self.assertNotEqual(h1, source.local_hash(pkg, self.dir))


class Wraps(unittest.TestCase):
    def test_globs(self):
        with tempfile.TemporaryDirectory() as tree:
            os.makedirs(f"{tree}/subprojects")
            for n in ("venus-protocol", "xml-rs", "paste-1-rs", "zlib"):
                open(f"{tree}/subprojects/{n}.wrap", "w").close()
            self.assertEqual(builder._wraps(tree, ["venus-protocol", "*-rs"]), ["paste-1-rs", "venus-protocol", "xml-rs"])
            with self.assertRaises(builder.BuildError):
                builder._wraps(tree, ["nothing-*"])


class LocalSource(unittest.TestCase):
    def test_only_top_patches_left_out(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = os.path.join(tmp, "x")
            for d in ("patches", "debian/patches", "src/patches"):
                os.makedirs(os.path.join(root, d))
                open(os.path.join(root, d, "a"), "w").close()
            builder._local_source(root, os.path.join(tmp, "tree"))
            self.assertFalse(os.path.exists(os.path.join(tmp, "tree", "patches")))
            self.assertTrue(os.path.exists(os.path.join(tmp, "tree", "debian", "patches", "a")))
            self.assertTrue(os.path.exists(os.path.join(tmp, "tree", "src", "patches", "a")))


class Changelog(unittest.TestCase):
    def test_entry(self):
        with tempfile.TemporaryDirectory() as tree:
            os.makedirs(f"{tree}/debian")
            with open(f"{tree}/debian/control", "w") as f:
                f.write("Source: fastfetch\n")
            with open(f"{tree}/debian/changelog", "w") as f:
                f.write("fastfetch (2.69.0+dfsg-1) unstable; urgency=medium\n")
            b = {"version": "2.70.0-1+armbian1~noble", "packaged": "2.69.0+dfsg-1",
                 "upstream": {"url": "u", "ref": "2.70.0", "commit": "17bb3fd2384bd814", "rebase": None}}
            builder._changelog(tree, b, "noble")
            text = open(f"{tree}/debian/changelog").read()
        self.assertTrue(text.startswith("fastfetch (2.70.0-1+armbian1~noble) noble; urgency=medium"))
        self.assertIn("fastfetch (2.69.0+dfsg-1) unstable", text)

    def test_local_source(self):
        with tempfile.TemporaryDirectory() as tree:
            os.makedirs(f"{tree}/debian")
            with open(f"{tree}/debian/control", "w") as f:
                f.write("Source: x\n")
            builder._changelog(tree, {"version": "0.1.0+armbian1~trixie", "packaged": None, "upstream": None}, "trixie")
            text = open(f"{tree}/debian/changelog").read()
        self.assertTrue(text.startswith("x (0.1.0+armbian1~trixie) trixie; urgency=medium"))
        self.assertIn("Armbian build: local source.", text)


def git(cwd, *args):
    subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=cwd, check=True,
                   capture_output=True)


def commit(repo, name, text):
    with open(os.path.join(repo, name), "w") as f:
        f.write(text)
    git(repo, "add", name)
    git(repo, "commit", "-q", "-m", name)
    return subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True).stdout.strip()


@unittest.skipUnless(shutil.which("git"), "needs git")
class Upstream(unittest.TestCase):
    """A fork rebased onto the branch it came from."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        self.base = os.path.join(self.tmp, "base")
        git(self.tmp, "init", "-q", "-b", "main", self.base)
        commit(self.base, "a", "1\n")
        self.fork = os.path.join(self.tmp, "fork")
        git(self.tmp, "clone", "-q", "-b", "main", self.base, self.fork)
        git(self.fork, "checkout", "-q", "-b", "feature")
        self.fork_head = commit(self.fork, "b", "fork\n")
        self.base_head = commit(self.base, "c", "new upstream\n")

    def up(self, **kw):
        return {"url": f"file://{self.fork}", "ref": "feature", "commit": self.fork_head,
                "rebase": {"url": f"file://{self.base}", "ref": "main", "commit": self.base_head}, **kw}

    def test_rebase(self):
        tree = os.path.join(self.tmp, "tree")
        builder._upstream(self.up(), tree)
        self.assertEqual(sorted(os.listdir(tree)), ["a", "b", "c"])

    def test_submodules(self):
        sub = os.path.join(self.tmp, "sub")
        git(self.tmp, "init", "-q", "-b", "main", sub)
        commit(sub, "s", "sub\n")
        git(self.fork, "-c", "protocol.file.allow=always", "submodule", "add", "-q", f"file://{sub}", "lib")
        git(self.fork, "commit", "-q", "-m", "submodule")
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.fork, capture_output=True, text=True).stdout.strip()
        commit(sub, "later", "not pinned\n")
        tree = os.path.join(self.tmp, "tree")
        builder._upstream({"url": f"file://{self.fork}", "ref": "feature", "commit": head, "rebase": None,
                           "submodules": True}, tree)
        self.assertEqual(sorted(os.listdir(os.path.join(tree, "lib"))), ["s"])

    def test_submodules_relative_url(self):
        sub = os.path.join(self.tmp, "sub")
        git(self.tmp, "init", "-q", "-b", "main", sub)
        commit(sub, "s", "sub\n")
        # The fork's origin is the base repository: "../sub" is next to it.
        git(self.fork, "-c", "protocol.file.allow=always", "submodule", "add", "-q", "../sub", "lib")
        git(self.fork, "commit", "-q", "-m", "submodule")
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.fork, capture_output=True, text=True).stdout.strip()
        # Away from the repositories: a relative URL must resolve through
        # origin, not through the build tree.
        tree = os.path.join(self.tmp, "build", "work", "tree")
        builder._upstream({"url": f"file://{self.fork}", "ref": "feature", "commit": head, "rebase": None,
                           "submodules": True}, tree)
        self.assertEqual(sorted(os.listdir(os.path.join(tree, "lib"))), ["s"])

    def test_branch_moved(self):
        tree = os.path.join(self.tmp, "tree")
        planned = self.fork_head
        commit(self.fork, "d", "after the plan\n")
        builder._upstream({"url": f"file://{self.fork}", "ref": "feature", "commit": planned, "rebase": None}, tree)
        self.assertEqual(sorted(os.listdir(tree)), ["a", "b"])

    def test_conflict_fails(self):
        commit(self.base, "b", "conflict\n")
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.base, capture_output=True, text=True).stdout.strip()
        up = self.up()
        up["rebase"]["commit"] = head
        with self.assertRaises(builder.BuildError):
            builder._upstream(up, os.path.join(self.tmp, "tree"))

    def test_version_file(self):
        self.assertEqual(source.file_version("27.0.0-devel\n"), "27.0.0")
        self.assertEqual(source.file_version("26.3.0-rc1"), "26.3.0~rc1")
        commit(self.base, "VERSION", "27.1.0-devel\n")
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.base, capture_output=True, text=True).stdout.strip()
        source._cache.clear()
        # Without rebase, the fork's own VERSION. With rebase, the base's.
        with self.assertRaises(net.FetchError):
            source.upstream({"url": f"file://{self.fork}", "ref": "feature", "version_file": "VERSION"})
        info = source.upstream({"url": f"file://{self.fork}", "ref": "feature", "version_file": "VERSION",
                                "meson_subprojects": ["venus-protocol"],
                                "rebase": {"url": f"file://{self.base}", "ref": "main"}})
        self.assertTrue(info["version"].startswith("27.1.0~git"))
        self.assertEqual(info["rebase"]["commit"], head)
        self.assertEqual(info["meson_subprojects"], ["venus-protocol"])

    def test_resolve_branch_version(self):
        source._cache.clear()
        info = source.upstream({"url": f"file://{self.fork}", "ref": "feature", "version": "2.0",
                                "rebase": {"url": f"file://{self.base}", "ref": "main"}})
        self.assertEqual(info["commit"], self.fork_head)
        self.assertEqual(info["rebase"]["commit"], self.base_head)
        self.assertRegex(info["version"], r"^2\.0~git\d{12}\.[0-9a-f]{10}$")
        with self.assertRaises(ValueError):
            source.upstream({"url": f"file://{self.fork}", "ref": "feature"})


@unittest.skipUnless(shutil.which("git"), "needs git")
class LatestTag(unittest.TestCase):
    def test_newest_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = os.path.join(tmp, "r")
            git(tmp, "init", "-q", "-b", "main", repo)
            commit(repo, "a", "1")
            for tag in ("mesa-26.2.5", "mesa-26.2.10", "mesa-26.3.0-rc3", "18.0-branchpoint", "other-99.0"):
                git(repo, "tag", tag)
            self.assertEqual(source.latest_tag(f"file://{repo}", "mesa-*"), "mesa-26.2.10")
            self.assertEqual(source.latest_tag(f"file://{repo}"), "other-99.0")
            with self.assertRaises(net.FetchError):
                source.latest_tag(f"file://{repo}", "none-*")


class Matrix(unittest.TestCase):
    """build-matrix: dependencies build first, and together with what needs them."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        pk = {"url": "https://deb.debian.org/debian", "suite": "sid", "package": "x"}
        for name, extra in (("libdrm", {}), ("mesa", {"build_depends": ["libdrm"]})):
            with open(os.path.join(self.tmp, f"{name}.yaml"), "w") as f:
                yaml.safe_dump({"name": name, "method": "build", "packaging": pk, "releases": ["resolute"],
                                "architectures": ["amd64"], **extra}, f)
        self.plan = os.path.join(self.tmp, "plan.json")
        entries = [{"config": n, "release": "resolute", "arch": "amd64", "target": "main",
                    "candidates": [{"url": n, "identity": f"{n}-1", "build": {"version": "1"}}]}
                   for n in ("libdrm", "mesa")]
        with open(self.plan, "w") as f:
            json.dump({"entries": entries}, f)

    def run_matrix(self, previous_ids, version="0", live=True):
        prev = os.path.join(self.tmp, "prev.json")
        with open(prev, "w") as f:
            json.dump({"files": [{"config": n, "release": "resolute", "arch": "amd64", "source": n,
                                  "upstream_id": i, "filename": f"{n}.deb", "version": version}
                                 for n, i in previous_ids]}, f)
        return subprocess.run(["python3", "-m", "extpkg", "build-matrix", "--configs", self.tmp, "--plan", self.plan,
                               "--previous", prev] + (["--live"] if live else []), capture_output=True, text=True)

    def matrix(self, previous_ids):
        r = self.run_matrix([(n, f"{n}-1") for n in previous_ids])
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(r.stdout)
        return [j["config"] for j in doc["deps"]], [j["config"] for j in doc["builds"]]

    def test_both_new(self):
        self.assertEqual(self.matrix([]), (["libdrm"], ["mesa"]))

    def test_only_takes_build_depends(self):
        """--only mesa (a pull request that changes mesa) also loads libdrm: mesa needs its build."""
        self.assertEqual(config.with_build_depends(self.tmp, ["mesa"]), ["mesa", "libdrm"])
        prev = os.path.join(self.tmp, "prev.json")
        with open(prev, "w") as f:
            json.dump({"files": [{"config": "libdrm", "release": "resolute", "arch": "amd64", "source": "libdrm",
                                  "upstream_id": "libdrm-1", "filename": "libdrm.deb", "version": "0"}]}, f)
        r = subprocess.run(["python3", "-m", "extpkg", "build-matrix", "--configs", self.tmp, "--plan", self.plan,
                            "--previous", prev, "--only", "mesa"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(r.stdout)
        self.assertEqual(([j["config"] for j in doc["deps"]], [j["config"] for j in doc["builds"]]),
                         (["libdrm"], ["mesa"]))

    def test_runner_and_platform(self):
        """armhf: a 32-bit container on the arm64 runner. Other architectures: no platform."""
        with open(self.plan) as f:
            doc = json.load(f)
        for e in doc["entries"]:
            e["arch"] = "armhf"
        with open(self.plan, "w") as f:
            json.dump(doc, f)
        for n in ("libdrm", "mesa"):
            path = os.path.join(self.tmp, f"{n}.yaml")
            with open(path) as f:
                pkg = yaml.safe_load(f)
            pkg["architectures"] = ["amd64", "armhf"]
            with open(path, "w") as f:
                yaml.safe_dump(pkg, f)
        r = self.run_matrix([])
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(r.stdout)
        self.assertEqual([(j["config"], j["runner"], j["platform"]) for j in doc["deps"] + doc["builds"]],
                         [("libdrm", "ubuntu-24.04-arm", "linux/arm/v7"), ("mesa", "ubuntu-24.04-arm", "linux/arm/v7")])
        self.assertEqual(config.PLATFORMS.get("amd64", ""), "")

    def test_script_syntax(self):
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        subprocess.run(["sh", "-n", os.path.join(root, "tools", "build-in-container.sh")], check=True)

    def test_mesa_changed_builds_libdrm_too(self):
        self.assertEqual(self.matrix(["libdrm"]), (["libdrm"], ["mesa"]))

    def test_libdrm_changed_alone(self):
        self.assertEqual(self.matrix(["mesa"]), (["libdrm"], []))

    def test_nothing_changed(self):
        self.assertEqual(self.matrix(["libdrm", "mesa"]), ([], []))

    def plan_version(self, name):
        with open(self.plan) as f:
            doc = json.load(f)
        return next(e for e in doc["entries"] if e["config"] == name)["candidates"][0]["build"]["version"]

    def test_changed_inputs_get_the_next_build_number(self):
        # mesa-1 is planned; mesa-0 with the same version "1~resolute" is uploaded.
        for live in (True, False):
            self.setUp()
            with open(self.plan) as f:
                doc = json.load(f)
            for e in doc["entries"]:
                e["candidates"][0]["build"]["version"] = "1+armbian1~resolute"
            with open(self.plan, "w") as f:
                json.dump(doc, f)
            r = self.run_matrix([("libdrm", "libdrm-1"), ("mesa", "mesa-0")], version="1+armbian1~resolute", live=live)
            self.assertEqual(r.returncode, 0, r.stderr)
            builds = json.loads(r.stdout)["builds"]
            self.assertEqual([(j["config"], j["version"]) for j in builds], [("mesa", "1+armbian1.1~resolute")])
            # The build jobs read the version from the plan.
            self.assertEqual(self.plan_version("mesa"), "1+armbian1.1~resolute")
            self.assertEqual(self.plan_version("libdrm"), "1+armbian1~resolute")

    def test_next_build_version(self):
        from extpkg.cli import next_build_version as nbv
        v = "2.71.0-1+armbian1~forky"
        self.assertEqual(nbv(v, set()), v)
        self.assertEqual(nbv(v, {"2.70.0-1+armbian1~forky"}), v)
        self.assertEqual(nbv(v, {v}), "2.71.0-1+armbian1.1~forky")
        # Only the newest build is kept: continue after it, never go back to v.
        self.assertEqual(nbv(v, {"2.71.0-1+armbian1.1~forky"}), "2.71.0-1+armbian1.2~forky")
        self.assertEqual(nbv("1:2.0~rc1-0+armbian1~sid", {"1:2.0~rc1-0+armbian1~sid"}), "1:2.0~rc1-0+armbian1.1~sid")

    def test_dependency_cycle_is_rejected(self):
        with open(os.path.join(self.tmp, "libdrm.yaml")) as f:
            doc = yaml.safe_load(f)
        doc["build_depends"] = ["mesa"]
        with open(os.path.join(self.tmp, "libdrm.yaml"), "w") as f:
            yaml.safe_dump(doc, f)
        with self.assertRaises(config.ConfigError):
            config.load_all(self.tmp)


class MatrixTwoLevels(unittest.TestCase):
    """build-matrix: mesa -> libclc -> translator. translator builds in base, libclc in deps."""

    NAMES = ("translator", "libclc", "mesa")

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        self.write({"translator": [], "libclc": ["translator"], "mesa": ["libclc"]})
        self.plan = os.path.join(self.tmp, "plan.json")
        entries = [{"config": n, "release": "trixie", "arch": "amd64", "target": "main",
                    "candidates": [{"url": n, "identity": f"{n}-1", "build": {"version": "1"}}]}
                   for n in self.NAMES]
        with open(self.plan, "w") as f:
            json.dump({"entries": entries}, f)

    def write(self, deps):
        pk = {"url": "https://deb.debian.org/debian", "suite": "sid", "package": "x"}
        for name, d in deps.items():
            extra = {"build_depends": d} if d else {}
            with open(os.path.join(self.tmp, f"{name}.yaml"), "w") as f:
                yaml.safe_dump({"name": name, "method": "build", "packaging": pk, "releases": ["trixie"],
                                "architectures": ["amd64"], **extra}, f)

    def matrix(self, previous):
        prev = os.path.join(self.tmp, "prev.json")
        with open(prev, "w") as f:
            json.dump({"files": [{"config": n, "release": "trixie", "arch": "amd64", "source": n,
                                  "upstream_id": f"{n}-1", "filename": f"{n}.deb", "version": "0"}
                                 for n in previous]}, f)
        r = subprocess.run(["python3", "-m", "extpkg", "build-matrix", "--configs", self.tmp, "--plan", self.plan,
                            "--previous", prev, "--live"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(r.stdout)
        return tuple([j["config"] for j in doc[k]] for k in ("base", "deps", "builds"))

    def test_all_new(self):
        self.assertEqual(self.matrix([]), (["translator"], ["libclc"], ["mesa"]))

    def test_mesa_changed_builds_both_levels(self):
        self.assertEqual(self.matrix(["translator", "libclc"]), (["translator"], ["libclc"], ["mesa"]))

    def test_libclc_changed_builds_translator(self):
        self.assertEqual(self.matrix(["translator", "mesa"]), (["translator"], ["libclc"], []))

    def test_nothing_changed(self):
        self.assertEqual(self.matrix(list(self.NAMES)), ([], [], []))

    def test_two_levels_are_accepted(self):
        self.assertEqual(len(config.load_all(self.tmp)), 3)

    def test_three_levels_are_rejected(self):
        self.write({"translator": ["headers"], "headers": []})
        with self.assertRaises(config.ConfigError):
            config.load_all(self.tmp)


class MatrixArchAll(unittest.TestCase):
    """build-matrix: a build that made no files (only _all.deb files, not the
    first architecture) gets no job for the same identity."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        pk = {"url": "https://deb.debian.org/debian", "suite": "sid", "package": "x"}
        for name, extra in (("tool", {}), ("app", {"build_depends": ["tool"]})):
            with open(os.path.join(self.tmp, f"{name}.yaml"), "w") as f:
                yaml.safe_dump({"name": name, "method": "build", "packaging": pk, "releases": ["trixie"],
                                "architectures": ["amd64", "arm64"], **extra}, f)
        self.plan = os.path.join(self.tmp, "plan.json")
        entries = [{"config": n, "release": "trixie", "arch": a, "target": "main",
                    "candidates": [{"url": n, "identity": f"{n}-1", "build": {"version": "1"}}]}
                   for n in ("tool", "app") for a in ("amd64", "arm64")]
        with open(self.plan, "w") as f:
            json.dump({"entries": entries}, f)

    def matrix(self, files, empty=(), identity="tool-1"):
        """files: (config, arch) of the previous manifest. empty: arch of tool builds without files."""
        prev = os.path.join(self.tmp, "prev.json")
        with open(prev, "w") as f:
            json.dump({"files": [{"config": n, "release": "trixie", "arch": a, "source": n,
                                  "upstream_id": f"{n}-1", "filename": f"{n}_{a}.deb", "version": "0"}
                                 for n, a in files],
                       "empty": [{"config": "tool", "release": "trixie", "arch": a, "target": "main",
                                  "source": "tool", "upstream_id": identity} for a in empty]}, f)
        r = subprocess.run(["python3", "-m", "extpkg", "build-matrix", "--configs", self.tmp, "--plan", self.plan,
                            "--previous", prev, "--live"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(r.stdout)
        return tuple([(j["config"], j["arch"]) for j in doc[k]] for k in ("deps", "builds"))

    APP = [("app", "amd64"), ("app", "arm64")]

    def test_empty_build_is_not_repeated(self):
        self.assertEqual(self.matrix([("tool", "amd64")] + self.APP, ["arm64"]), ([], []))

    def test_empty_build_of_other_identity_builds(self):
        self.assertEqual(self.matrix([("tool", "amd64")] + self.APP, ["arm64"], "tool-0"), ([("tool", "arm64")], []))

    def test_without_empty_record_builds(self):
        """The arm64 build can make an arm64-only package: only its own empty result skips it."""
        self.assertEqual(self.matrix([("tool", "amd64")] + self.APP), ([("tool", "arm64")], []))

    def test_dependency_comes_from_first_arch(self):
        """app changed on arm64: tool builds on amd64, where its _all.deb files come from."""
        self.assertEqual(self.matrix([("tool", "amd64"), self.APP[0]], ["arm64"]), ([("tool", "amd64")], [("app", "arm64")]))

    def versions(self, files, only="tool"):
        """Versions of the tool jobs. files: (arch, identity, version) of tool in the
        previous manifest. Planned: tool-1, version V."""
        v = "1+armbian1~trixie"
        with open(self.plan) as f:
            doc = json.load(f)
        for e in doc["entries"]:
            e["candidates"][0]["build"]["version"] = v
        with open(self.plan, "w") as f:
            json.dump(doc, f)
        prev = os.path.join(self.tmp, "prev.json")
        with open(prev, "w") as f:
            json.dump({"files": [{"config": "tool", "release": "trixie", "arch": a, "source": "tool",
                                  "upstream_id": i, "filename": f"tool_{a}.deb", "version": ver}
                                 for a, i, ver in files]}, f)
        r = subprocess.run(["python3", "-m", "extpkg", "build-matrix", "--configs", self.tmp, "--plan", self.plan,
                            "--previous", prev, "--live"] + (["--only", only] if only else []),
                           capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(r.stdout)
        return {(j["arch"], j["version"]) for j in doc["deps"] + doc["builds"] if j["config"] == "tool"}

    def test_new_arch_takes_the_build_number_of_the_first_arch(self):
        """amd64 is published as build 1. The first arm64 build needs the same version for the _all.deb files."""
        self.assertEqual(self.versions([("amd64", "tool-1", "1+armbian1.1~trixie")]),
                         {("arm64", "1+armbian1.1~trixie")})

    def test_new_arch_and_changed_inputs_get_one_build_number(self):
        self.assertEqual(self.versions([("amd64", "tool-0", "1+armbian1~trixie")]),
                         {("amd64", "1+armbian1.1~trixie"), ("arm64", "1+armbian1.1~trixie")})

    def test_other_upload_histories_get_one_build_number(self):
        v = "1+armbian1~trixie"
        self.assertEqual(self.versions([("amd64", "tool-0", v), ("arm64", "tool-0", v),
                                        ("arm64", "tool-00", "1+armbian1.1~trixie")]),
                         {("amd64", "1+armbian1.2~trixie"), ("arm64", "1+armbian1.2~trixie")})

    def test_unchanged_dependency_keeps_its_published_version(self):
        """app is new on both architectures: tool builds again, with the version in the manifest."""
        self.assertEqual(self.versions([("amd64", "tool-1", "1+armbian1.1~trixie"),
                                        ("arm64", "tool-1", "1+armbian1.1~trixie")], only=None),
                         {("amd64", "1+armbian1.1~trixie"), ("arm64", "1+armbian1.1~trixie")})

    def test_unchanged_dependency_takes_the_version_of_the_first_arch(self):
        """The same identity is published as build 1 on amd64 and as build 0 on arm64."""
        self.assertEqual(self.versions([("amd64", "tool-1", "1+armbian1.1~trixie"),
                                        ("arm64", "tool-1", "1+armbian1~trixie")], only=None),
                         {("amd64", "1+armbian1.1~trixie"), ("arm64", "1+armbian1.1~trixie")})

    def test_unchanged_dependency_takes_the_version_of_another_arch(self):
        """Only arm64 is published: the amd64 build takes its version, for the _all.deb files."""
        self.assertEqual(self.versions([("arm64", "tool-1", "1+armbian1~trixie")], only=None),
                         {("amd64", "1+armbian1~trixie"), ("arm64", "1+armbian1~trixie")})

    def test_first_arch(self):
        pkg = {"architectures": ["arm64", "amd64", "riscv64"], "skip": ["noble/arm64"]}
        self.assertEqual(config.first_arch(pkg, "trixie"), "arm64")
        self.assertEqual(config.first_arch(pkg, "noble"), "amd64")
        self.assertIsNone(config.first_arch({"architectures": ["riscv64"]}, "resolute"))


class PublishedAll(unittest.TestCase):
    """A run that builds a dependency for armhf only takes its _all.deb files from the signed repository."""

    VERSION = "1.0-1+armbian1~trixie"

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        self.pkgs = [{"name": "dep", "architectures": ["arm64", "armhf"], "target": "desktop"}]
        self.deps = os.path.join(self.tmp, "deps")
        os.makedirs(f"{self.deps}/dep/trixie/armhf")
        with open(f"{self.deps}/dep/trixie/armhf/build.json", "w") as f:
            json.dump({"version": self.VERSION, "files": []}, f)
        self.repo = os.path.join(self.tmp, "repo")
        os.makedirs(self.repo)
        self.calls = []
        stanza = lambda pkg, src, ver: {"Package": pkg, "Source": src, "Version": ver, "Architecture": "all",
                                        "Filename": f"pool/{pkg}_{ver}_all.deb", "SHA256": "abc"}
        self.index = {"apt": [], "beta": [stanza("dep-common", "dep", self.VERSION),
                                         stanza("other-common", "other", self.VERSION),
                                         stanza("dep-common", "dep", "0.9-1+armbian1~trixie")]}
        orig_packages, orig_download = builder.apt.Repo.packages, net.download
        self.addCleanup(setattr, builder.apt.Repo, "packages", orig_packages)
        self.addCleanup(setattr, net, "download", orig_download)

        def packages(repo, arch):
            self.calls.append((repo.url.rsplit("/", 1)[1], repo.suite, repo.components, arch))
            return self.index[repo.url.rsplit("/", 1)[1]]

        def download(url, dest, *a, **k):
            open(dest, "w").close()
            return "abc", 0
        builder.apt.Repo.packages = packages
        net.download = download

    def fetch(self, arch="armhf"):
        return [os.path.basename(p) for p in builder._published_all(self.pkgs, "dep", "trixie", arch, self.deps, self.repo)]

    def test_stable_then_beta_only_this_source_and_version(self):
        self.assertEqual(self.fetch(), [f"dep-common_{self.VERSION}_all.deb"])
        self.assertEqual(self.calls, [("apt", "trixie", ["trixie-desktop"], "arm64"),
                                      ("beta", "trixie", ["trixie-desktop"], "arm64")])

    def test_first_arch_builds_its_own(self):
        self.assertEqual(self.fetch("arm64"), [])
        self.assertEqual(self.calls, [])

    def test_no_build_of_this_run(self):
        os.remove(f"{self.deps}/dep/trixie/armhf/build.json")
        self.assertEqual(self.fetch(), [])

    def test_wrong_hash_fails(self):
        net.download = lambda url, dest, *a, **k: (open(dest, "w").close(), ("bad", 0))[1]
        with self.assertRaises(builder.BuildError):
            self.fetch()


class NoPublished:
    def version(self, *args):
        return None


@unittest.skipUnless(shutil.which("dpkg-deb"), "needs dpkg-deb")
class Publish(unittest.TestCase):
    """Place the files of a build, as the publish job does."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        self.pkg = {"name": "fastfetch", "method": "build", "target": "utils"}
        self.entry = {"config": "fastfetch", "release": "noble", "arch": "amd64", "target": "utils",
                      "dir": "extra/noble-utils"}
        self.cand = {"url": DSC, "filename": "fastfetch_2.69.0+dfsg-1.dsc", "sha256": None,
                     "identity": "build1|a|b|-|2.70.0-1+armbian1~noble", "signature": "verified",
                     "build": {"version": "2.70.0-1+armbian1~noble"}}

    def built(self, identity, packages=("fastfetch",)):
        d = os.path.join(self.tmp, "built", "fastfetch", "noble", "amd64")
        os.makedirs(d, exist_ok=True)
        files = []
        for p in packages:
            name = f"{p}_2.70.0-1+armbian1~noble_amd64.deb"
            build_deb(os.path.join(d, name), p, "2.70.0-1+armbian1~noble")
            files.append(name)
        with open(os.path.join(d, "build.json"), "w") as f:
            json.dump({"identity": identity, "version": "2.70.0-1+armbian1~noble", "files": files}, f)

    def fetcher(self, previous=None):
        f = pipeline.Fetcher([self.pkg], os.path.join(self.tmp, "out"), os.path.join(self.tmp, "cache"), NoPublished())
        f.progress = net.Progress("test", 1)
        f.built = os.path.join(self.tmp, "built")
        f.previous = pipeline.index_previous(previous)
        f.previous_empty = pipeline.index_empty(previous)
        return f

    def test_places_every_file(self):
        self.built(self.cand["identity"], ("fastfetch", "fastfetch-extra"))
        f = self.fetcher()
        f.group([(self.entry, self.cand)])
        self.assertEqual(sorted(x["beta"] for x in f.files), [
            "debs-beta/extra/noble-utils/fastfetch-extra_2.70.0-1+armbian1~noble_amd64.deb",
            "debs-beta/extra/noble-utils/fastfetch_2.70.0-1+armbian1~noble_amd64.deb"])
        self.assertEqual({x["upstream_id"] for x in f.files}, {self.cand["identity"]})

    def test_repositories(self):
        self.built(self.cand["identity"])
        for repos, beta, stable in ((["beta"], True, False), (["stable"], False, True), (["stable", "beta"], True, True)):
            with self.subTest(repos=repos):
                self.pkg["repositories"] = repos
                f = self.fetcher()
                f.out = os.path.join(self.tmp, "out-" + "-".join(repos))
                f.group([(self.entry, self.cand)])
                self.assertEqual(bool(f.files[0]["beta"]), beta)
                self.assertEqual(bool(f.files[0]["stable"]), stable)

    def test_build_without_files_is_recorded(self):
        """A build that made no files goes to "empty". The next run carries it."""
        self.built(self.cand["identity"], ())
        f = self.fetcher()
        f.group([(self.entry, self.cand)])
        self.assertEqual((f.files, f.skipped), ([], []))
        self.assertEqual([(x["arch"], x["upstream_id"]) for x in f.empty], [("amd64", self.cand["identity"])])
        shutil.rmtree(os.path.join(self.tmp, "built"))
        g = self.fetcher({"files": [], "empty": f.empty})
        g.group([(self.entry, self.cand)])
        self.assertEqual((g.files, g.skipped, g.empty), ([], [], f.empty))

    def test_other_identity_is_not_built(self):
        self.built("build1|old")
        f = self.fetcher()
        f.group([(self.entry, self.cand)])
        self.assertEqual(f.files, [])
        self.assertEqual(f.skipped[0]["reason"], "build output is from another plan")

    def test_unchanged_follows_repositories(self):
        """A file built for both repositories, then the config says beta only."""
        self.built(self.cand["identity"])
        f = self.fetcher()
        f.group([(self.entry, self.cand)])
        self.assertTrue(f.files[0]["stable"])
        self.pkg["repositories"] = ["beta"]
        g = self.fetcher({"files": f.files})
        g.group([(self.entry, self.cand)])
        self.assertTrue(g.files[0]["unchanged"])
        self.assertIsNone(g.files[0]["stable"])
        self.assertTrue(g.files[0]["beta"])
        from extpkg import retention
        _, removed = retention.plan_removal({"files": f.files}, g.files, [], {"fastfetch"}, {})
        self.assertEqual(removed, [f.files[0]["stable"]])

    def test_unchanged_carries_every_file(self):
        self.built(self.cand["identity"], ("fastfetch", "fastfetch-extra"))
        f = self.fetcher()
        f.group([(self.entry, self.cand)])
        g = self.fetcher({"files": f.files})
        g.built = None
        g.group([(self.entry, self.cand)])
        self.assertEqual(len(g.files), 2)
        self.assertTrue(all(x["unchanged"] for x in g.files))

    def beta_repo(self, files):
        """A beta repository with the beta files of a run, as file:// URL."""
        import gzip
        from extpkg import published as pub
        root = os.path.join(self.tmp, "beta")
        stanzas = []
        for x in files:
            pool = os.path.join("pool", x["filename"])
            os.makedirs(os.path.join(root, "pool"), exist_ok=True)
            shutil.copy(os.path.join(self.tmp, "out", x["beta"]), os.path.join(root, pool))
            stanzas.append(f"Package: {x['package']}\nVersion: {x['version']}\nArchitecture: amd64\n"
                           f"Filename: {pool}\nSHA256: {x['sha256']}\nDescription: test\n")
        d = os.path.join(root, "dists", "noble", "noble-utils", "binary-amd64")
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "Packages.gz"), "wb") as f:
            f.write(gzip.compress("\n".join(stanzas).encode()))
        return pub.Published("file://" + root)

    def beta_only_run(self):
        self.built(self.cand["identity"])
        self.pkg["repositories"] = ["beta"]
        f = self.fetcher()
        f.group([(self.entry, self.cand)])
        self.assertIsNone(f.files[0]["stable"])
        self.pkg["repositories"] = ["stable", "beta"]
        return f

    def test_unchanged_goes_to_stable(self):
        """A file built for beta only, then the config allows stable: take it from beta."""
        f = self.beta_only_run()
        g = self.fetcher({"files": f.files})
        g.out = os.path.join(self.tmp, "out2")
        g.built = None
        g.beta = self.beta_repo(f.files)
        sent = []
        g.sink = sent.extend
        g.group([(self.entry, self.cand)])
        x = g.files[0]
        self.assertTrue(x["unchanged"])
        self.assertEqual(x["stable"], "debs/extra/noble-utils/" + x["filename"])
        self.assertEqual(net.sha256_file(os.path.join(g.out, x["stable"])), x["sha256"])
        self.assertEqual([p for p, _ in sent], [x["stable"]])

    def test_unchanged_bad_cache_stays_beta(self):
        """A cached beta file with other content: not added to stable, removed from the cache."""
        f = self.beta_only_run()
        g = self.fetcher({"files": f.files})
        g.out = os.path.join(self.tmp, "out2")
        g.built = None
        g.beta = self.beta_repo(f.files)
        url, _ = g.beta.file("noble", "utils", "amd64", "fastfetch", f.files[0]["version"])
        bad = g._download({"url": url, "filename": f.files[0]["filename"]})
        with open(bad, "wb") as fh:
            fh.write(b"bad")
        g.group([(self.entry, self.cand)])
        self.assertIsNone(g.files[0]["stable"])
        self.assertFalse(os.path.exists(bad))

    def test_unchanged_not_newer_stays_beta(self):
        """Stable has the same version: the file stays in beta only."""
        f = self.beta_only_run()
        g = self.fetcher({"files": f.files})
        g.built = None
        g.beta = self.beta_repo(f.files)

        class Same:
            def version(self, *args):
                return f.files[0]["version"]
        g.pub = Same()
        g.group([(self.entry, self.cand)])
        self.assertIsNone(g.files[0]["stable"])

    def test_unchanged_other_file_in_beta(self):
        """The beta repository has another file for this version: do not add it."""
        f = self.beta_only_run()
        g = self.fetcher({"files": [{**f.files[0], "sha256": "0" * 64}]})
        g.built = None
        g.beta = self.beta_repo(f.files)
        g.group([(self.entry, self.cand)])
        self.assertIsNone(g.files[0]["stable"])


if __name__ == "__main__":
    unittest.main()
