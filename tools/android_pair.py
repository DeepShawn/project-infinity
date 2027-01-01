"""Identify the real pair of Debug APKs used for the clean-emulator check."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from zipfile import ZipFile

LOCAL = "io.github.deepshawn.infinity.debug"
RUN = re.compile(re.escape(LOCAL) + r"\.r[1-9][0-9]{0,18}a[1-9][0-9]{0,5}")
SHA = re.compile("[0-9a-f]{64}")
UID = re.compile("[1-9][0-9]{4,}")


def require(ok, message):
    if not ok:
        raise ValueError("Android Debug: " + message)


def debug_package(name):
    require(isinstance(name, str) and (name == LOCAL or RUN.fullmatch(name)), "invalid package")
    return name


def sha(path):
    with Path(path).open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def single_package(listing):
    """A fresh emulator running a local check can also use a CI artifact."""
    matches = [s.removeprefix("package:") for s in listing.splitlines()
               if s.startswith("package:" + LOCAL)]
    require(len(matches) == 1, "expected exactly one debug package on the emulator")
    return debug_package(matches[0])


def describe(path):
    sdk = Path(os.environ["ANDROID_HOME"]) / "build-tools/36.0.0"
    badging = subprocess.check_output([sdk / "aapt2", "dump", "badging", path], text=True)
    title = re.search("^application-label:'([^']+)'", badging, re.M)
    info = re.search(r"^package: name='([^']+)' versionCode='([0-9]+)' versionName='([^']+)'", badging, re.M)
    require(title and info and "launchable-activity: name='io.github.deepshawn.infinity.Game'" in badging,
            "launcher identity")
    signature = subprocess.check_output([sdk / "apksigner", "verify", "--verbose", "--print-certs", path], text=True)
    certs = re.findall(r"^Signer #[0-9]+ certificate SHA-256 digest: ([0-9a-f]{64})$", signature, re.M)
    require(len(certs) == 1 and "Verified using v2 scheme (APK Signature Scheme v2): true" in signature,
            "expected one verified test signer")
    with ZipFile(path) as package:
        engine = package.read("lib/x86_64/libinfinity.so")
        require(engine[:5] == b"\x7fELF\x02" and engine[18:20] == b">\x00", "wrong architecture")
    return dict(package=debug_package(info[1]), build=int(info[2]), version=info[3], label=title[1],
                sha256=sha(path), certificate=certs[0], library=hashlib.sha256(engine).hexdigest())


def validate(pair):
    local, product = pair["local"], pair["product"]
    require(debug_package(local["package"]) == LOCAL and RUN.fullmatch(debug_package(product["package"])),
            "different package IDs required")
    for record in (local, product):
        for k in ["sha256", "certificate", "library"]:
            require(SHA.fullmatch(record[k]), "invalid " + k)
    require(local["certificate"] != product["certificate"], "two separate test signers required")
    require(local["sha256"] != product["sha256"] and local["library"] == product["library"],
            "expected distinct APKs containing the same engine")
    version = product["version"]
    require(version == local["version"] and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+-debug", version)
            and local["build"] == product["build"] > 0, "different versions")
    attempt = product["package"].rsplit("a", 1)[1]
    label = f"掌中无限 · {version.removesuffix('-debug')} · {product['build'] % 1_000_000}.{attempt}"
    require(local["label"] == "掌中无限" and product["label"] == label, "versioned launcher title")
    return product["package"]


def read_identity(adb, package, field):
    """Repeat only the read that failed, without extending its 120 second budget."""
    # Explicitly limit retries to these two read-only operations. Never
    # repeat an install, write, launcher intent, or a different command.
    args = {"uid": ["id", "-u"], "files": ["ls", "-1"]}[field]
    query = [adb, "shell", "run-as", debug_package(package), *args]
    deadline = time.monotonic() + 120
    for attempt in range(3):
        left = deadline - time.monotonic()
        if left <= 0:
            raise subprocess.TimeoutExpired(query, 120)
        try:
            result = subprocess.check_output(query, text=True, timeout=left).strip()
        except subprocess.CalledProcessError as error:
            if error.returncode != 255 or attempt == 2:
                raise
            delay = 0.25 * (attempt + 1)
            if time.monotonic() + delay >= deadline:
                raise subprocess.TimeoutExpired(query, 120) from error
            print(f"{field} query for {package} exited 255, rechecking the same package", file=sys.stderr)
            time.sleep(delay)
            continue
        if field == "uid":
            require(UID.fullmatch(result), "invalid install UID")
        return result


def install(adb, pair, original, product):
    """Use a new emulator. No uninstall, overwrite or copy of the old sandbox."""
    current = validate(pair)
    require(sha(original) == pair["local"]["sha256"] and sha(product) == pair["product"]["sha256"],
            "wrong downloaded package")

    def run(*args):
        return subprocess.check_output([adb, *args], text=True, timeout=120).strip()

    require(any(run("shell", "getprop", k) == "1" for k in ("ro.kernel.qemu", "ro.boot.qemu")),
            "requires an emulator")
    require(not run("shell", "pm", "list", "packages", LOCAL), "requires a clean AVD")
    require("Success" in run("install", original), "install local build")
    marker = "infinity-local-" + pair["local"]["sha256"][:16]
    before = read_identity(adb, LOCAL, "uid")
    run("shell", "run-as", LOCAL, "touch", marker)
    require("Success" in run("install", product), "install build alongside")
    state = dict(old=before, retained=read_identity(adb, LOCAL, "uid"),
                 new=read_identity(adb, current, "uid"),
                 marker=marker in read_identity(adb, LOCAL, "files").splitlines(),
                 copied=marker in read_identity(adb, current, "files").splitlines())
    pair["install"] = state
    confirm(pair)
    return current


def confirm(pair):
    package = validate(pair)
    state = pair["install"]
    require(all(UID.fullmatch(state[k]) for k in ("old", "retained", "new"))
            and state["old"] == state["retained"] != state["new"]
            and state["marker"] is True and state["copied"] is False, "lost or merged storage")
    return package


def main(op, *args):
    if op == "describe":
        local, product, output = map(Path, args)
        pair = dict(local=describe(local), product=describe(product))
        selected = validate(pair)
        require(selected == LOCAL + "." + os.environ["INFINITY_DEBUG_SLOT"], "unexpected workflow identity")
    elif op == "installed":
        print(single_package(sys.stdin.read()))
        return
    elif op == "install":
        adb, folder, product, output = map(Path, args)
        pair = json.loads((folder / "pair.json").read_bytes())
        selected = install(adb, pair, folder / "original.apk", product)
    else:
        raise ValueError("unknown operation")
    output.write_text(json.dumps(pair, ensure_ascii=False, indent=2) + "\n")
    print(selected)


if __name__ == "__main__":
    main(*sys.argv[1:])
