"""Confirm the exact Pages upload is listed and contains this build before deploying it."""
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
import tarfile
import time


def verify(folder, raw):
    """Compare ordinary files in memory. Never extract the tar to disk."""
    entries = list(folder.rglob("*"))
    if any(p.is_symlink() for p in entries):
        raise ValueError("Link in build directory")
    files = {p.relative_to(folder).as_posix(): p for p in entries if p.is_file()}
    if "index.html" not in files:
        raise ValueError("Empty or incomplete web build")
    limit = sum(p.stat().st_size for p in files.values()) + 4096*len(entries) + 2**20
    if len(raw) > limit:
        raise ValueError("Unexpected Pages archive size")
    seen = set()
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as stream:
        for item in stream:
            path = PurePosixPath(item.name)
            if path.is_absolute() or ".." in path.parts or "\\" in item.name:
                raise ValueError("Unsafe archive path")
            if item.isdir():
                if path.parts and not folder.joinpath(*path.parts).is_dir():
                    raise ValueError("Unexpected directory")
                continue
            key = path.as_posix()
            if not item.isfile() or key not in files or key in seen:
                raise ValueError("Unexpected Pages entry " + key)
            seen.add(key)
            target = files[key]
            if item.size != target.stat().st_size or stream.extractfile(item).read() != target.read_bytes():
                raise ValueError("Different Pages content for " + key)
    if seen != files.keys():
        raise ValueError("Missing Pages files: " + str(sorted(files.keys() - seen)))
    return len(seen)


def github(endpoint):
    # Runner credentials remain in GH_TOKEN, outside the command line and log.
    return subprocess.run(["gh", "api", endpoint], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          check=True, timeout=45).stdout


def visible(repository, run, name, artifact, fetch=github, wait=time.sleep):
    if (not re.fullmatch(r"[\w.-]+/[\w.-]+", repository)
            or not re.fullmatch(r"github-pages(?:-\d+)?", name)
            or not str(artifact).isdecimal() or not str(run).isdecimal()):
        raise ValueError("Invalid Pages upload identity")
    root = f"repos/{repository}/actions"
    query = f"{root}/runs/{run}/artifacts?name={name}&per_page=100"
    for attempt, delay in enumerate((0, 2, 4, 8, 16, 24), 1):
        if delay:
            wait(delay)
        try:
            rows = [item for item in json.loads(fetch(query))["artifacts"]
                    if item["name"] == name and not item["expired"]]
            if len(rows) > 1:
                raise ValueError("Ambiguous Pages upload name")
            if not rows or rows[0]["id"] != int(artifact):
                print(f"Upload {artifact} not visible in run {run} on attempt {attempt}")
                continue
            record = rows[0]
            origin = record.get("workflow_run")
            if origin is not None and origin["id"] != int(run):
                raise ValueError("Pages archive from another run")
            if not re.fullmatch(r"sha256:[0-9a-f]{64}", record.get("digest") or "") or record["size_in_bytes"] <= 0:
                raise ValueError("Pages artifact digest or size missing")
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            print(f"Artifact service unavailable on attempt {attempt}")
            continue
        print(f"Found Pages upload {artifact} · {record['digest']}")
        return record
    raise RuntimeError(f"Could not find Pages upload {artifact} in run {run}")


if __name__ == "__main__":
    if sys.argv[1:] == ["visible"]:
        visible(os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_RUN_ID"],
                os.environ["PAGES_NAME"], os.environ["PAGES_ID"])
    elif len(sys.argv) == 4 and sys.argv[1] == "compare":
        count = verify(Path(sys.argv[2]), Path(sys.argv[3]).read_bytes())
        print(f"Pages archive matches the build · {count} files")
    else:
        sys.exit("Use visible or compare <built-directory> <artifact.tar>")
