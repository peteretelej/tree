"""Prepare the release draft, then publish it after cargo publish succeeds."""

import hashlib
import http.client
import json
import os
import subprocess
import sys
import tempfile
from contextlib import closing
from pathlib import Path

repo = os.environ["GITHUB_REPOSITORY"]
tag = os.environ["GITHUB_REF_NAME"]
commit = os.environ["GITHUB_SHA"]
marker = f"<!-- tree release {os.environ['GITHUB_RUN_ID']} {commit} -->"
releases = f"repos/{repo}/releases"
bot = "github-actions[bot]"


def api(endpoint, *args):
    data = subprocess.check_output(["gh", "api", endpoint, *args], cwd=Path.cwd(), timeout=180)
    return json.loads(data) if data else None


def entries(endpoint):
    pages = api(endpoint, "--paginate", "--slurp")
    if not pages or not all(isinstance(page, list) for page in pages):
        sys.exit(f"Invalid listing for {endpoint}")
    return [item for page in pages for item in page]


def find_release():
    # The release's target_commitish is ignored for existing tags.
    target = api(f"repos/{repo}/git/ref/tags/{tag}")["object"]
    if target["type"] == "tag":
        target = api(f"repos/{repo}/git/tags/{target['sha']}")["object"]
    if target["type"] != "commit" or target["sha"] != commit:
        sys.exit(f"{tag} no longer points to {commit}")
    matches = [r for r in entries(releases) if r["tag_name"] == tag]
    if not matches:
        return None
    if len(matches) != 1:
        sys.exit(f"Multiple releases for {tag}")
    release = matches[0]
    if (
        type(release["draft"]) is not bool
        or type(release["id"]) is not int
        or release["author"]["login"] != bot
        or not (release["body"] or "").startswith(marker)
    ):
        sys.exit(f"Existing release for {tag} does not belong to this run")
    if release["prerelease"] is not False:
        sys.exit(f"Unexpected prerelease for {tag}")
    return release


def find_draft():
    release = find_release()
    if release is None:
        return None
    if not release["draft"]:
        sys.exit(f"Release for {tag} is already published")
    return release["id"]


def files():
    for platform in ("Linux-amd64", "Linux-arm64", "macOS-amd64", "macOS-arm64"):
        name = f"tree-{tag}-{platform}"
        yield Path("assets", name, f"{name}.tar.gz")
    for platform in ("Windows-64bit", "Windows-32bit", "Windows-arm64"):
        name = f"tree-{tag}_{platform}"
        yield Path("assets", f"{name}-exe", f"{name}.exe")
        name = f"tree-{tag}-{platform}"
        for ext in ("msi", "zip"):
            yield Path("assets", f"{name}-{ext}", f"{name}.{ext}")


def assets(release_id, expected):
    found = {}
    for asset in entries(f"{releases}/{release_id}/assets"):
        name = asset["name"]
        if (
            name not in expected
            or name in found
            or type(asset["id"]) is not int
            or asset["uploader"]["login"] != bot
            or asset["label"]
            or asset["state"] not in ("starter", "uploaded")
        ):
            sys.exit(f"Unexpected or unowned asset in release {release_id}")
        found[name] = asset
    return found


def matches(asset, expected):
    return asset["state"] == "uploaded" and [asset["size"], asset["digest"]] == expected


def verify_assets(release_id, expected):
    if set(expected) != {path.name for path in files()}:
        sys.exit("Invalid asset manifest")
    remote = assets(release_id, expected)
    for name, metadata in expected.items():
        if name not in remote or not matches(remote[name], metadata):
            sys.exit(f"Missing, incomplete or mismatched upload: {name}")


def draft():
    paths = {path.name: path for path in files()}
    expected = {}
    for name, path in paths.items():
        if not path.is_file() or not (size := path.stat().st_size):
            sys.exit(f"Missing or empty {path}")
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        expected[name] = [size, f"sha256:{digest}"]

    release_id = find_draft()
    if release_id is None:
        created = api(
            releases, "-X", "POST", "-f", f"tag_name={tag}",
            "-f", f"target_commitish={commit}", "-f", f"name=tree Release {tag}",
            "-f", f"body={marker}", "-F", "draft=true", "-F", "generate_release_notes=true",
        )
        release_id = created["id"]
        if release_id is None or find_draft() != release_id:
            sys.exit("Cannot identify the newly created draft")

    remote = assets(release_id, expected)
    for name, path in paths.items():
        if name in remote:
            asset = remote[name]
            if matches(asset, expected[name]):
                continue
            api(f"{releases}/assets/{asset['id']}", "-X", "DELETE")
        api(
            f"https://uploads.github.com/{releases}/{release_id}/assets?name={name}",
            "-X", "POST", "-H", "Content-Type: application/octet-stream", "--input", path,
        )
    if find_draft() != release_id:
        sys.exit(f"Draft {release_id} changed or disappeared")
    verify_assets(release_id, expected)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print("verified=" + json.dumps({"id": release_id, "assets": expected}), file=output)


def publish():
    verified = json.loads(os.environ["VERIFIED_DRAFT"])
    release_id = verified["id"]
    release = find_release()
    if type(release_id) is not int or release is None or release["id"] != release_id:
        sys.exit(f"Release {release_id} changed or disappeared")
    verify_assets(release_id, verified["assets"])
    if release["draft"]:
        api(f"{releases}/{release_id}", "-X", "PATCH", "-F", "draft=false")


def check_crate():
    version = tag.removeprefix("v")
    with closing(http.client.HTTPSConnection("crates.io", timeout=30)) as registry:
        registry.request(
            "GET", f"/api/v1/crates/rust_tree/{version}",
            headers={"User-Agent": f"rust_tree release (https://github.com/{repo})"},
        )
        response = registry.getresponse()
        if response.status == 404:
            return
        if response.status != 200:
            sys.exit(f"Cannot check rust_tree {version} on crates.io (HTTP {response.status})")
        published = json.load(response)["version"]

    if (
        published["crate"] != "rust_tree"
        or published["num"] != version
        or published["yanked"] is not False
    ):
        sys.exit(f"Unexpected or yanked crate for rust_tree {version}")
    with tempfile.TemporaryDirectory() as target:
        subprocess.run(
            ["cargo", "package", "--locked", "--target-dir", target],
            cwd=Path.cwd(), check=True, timeout=900,
        )
        package = Path(target, "package", f"rust_tree-{version}.crate")
        if hashlib.sha256(package.read_bytes()).hexdigest() != published["checksum"]:
            sys.exit(f"Published rust_tree {version} differs from the package for {commit}")
    print(f"Verified rust_tree {version} on crates.io, skipping upload")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print("published=true", file=output)


if __name__ == "__main__":
    if sys.argv[1:] == ["draft"]:
        draft()
    elif sys.argv[1:] == ["publish"]:
        publish()
    elif sys.argv[1:] == ["check-crate"]:
        check_crate()
    else:
        sys.exit("Usage: release.py draft|publish|check-crate")
