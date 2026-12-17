"""Publish only the development Workers, compensating for a partial switch."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from urllib.request import Request, urlopen
from uuid import UUID

from prepare import SITES, current, require

HERE = Path(__file__).resolve().parent
LIVE = {group: "https://" + short + ".vibe-engine.com" for group, short in SITES.items()}


def public_env():
    return {key: os.environ[key] for key in ("HOME", "PATH", "TMPDIR", "LANG") if key in os.environ}


def deployment(group, version=None):
    account = os.environ["CLOUDFLARE_ACCOUNT_ID"]
    token = os.environ["CLOUDFLARE_API_TOKEN"]
    require(token and re.fullmatch("[0-9a-f]{32}", account), "missing docs-next credentials")
    worker = "vibe-" + SITES[group]
    url = f"https://api.cloudflare.com/client/v4/accounts/{account}/workers/scripts/{worker}/deployments"
    headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
    data = None
    if version:
        body = dict(strategy="percentage", versions=[dict(version_id=version, percentage=100)])
        data = json.dumps(body).encode()
    with urlopen(Request(url, data=data, headers=headers), timeout=30) as response:
        result = json.load(response)
    require(result["success"], f"Cloudflare deployment request failed for {worker}")
    if version:
        return
    latest = max(result["result"]["deployments"], key=lambda row: row["created_on"])
    versions = latest["versions"]
    require(len(versions) == 1 and versions[0]["percentage"] == 100, "split traffic detected")
    return str(UUID(versions[0]["version_id"]))


def upload(root, group, sha):
    worker = "vibe-" + SITES[group]
    assets = dict(directory="./" + group, html_handling="auto-trailing-slash",
                  not_found_handling="404-page")
    config = dict(name=worker, compatibility_date="2026-01-01", workers_dev=False,
                  preview_urls=True, assets=assets)
    path = root / (group + ".json")
    path.write_text(json.dumps(config))
    output = root / (group + ".jsonl")
    env = dict(public_env(), WRANGLER_OUTPUT_FILE_PATH=str(output), CI="true",
               CLOUDFLARE_ACCOUNT_ID=os.environ["CLOUDFLARE_ACCOUNT_ID"],
               CLOUDFLARE_API_TOKEN=os.environ["CLOUDFLARE_API_TOKEN"])
    cmd = [HERE / "node_modules/.bin/wrangler", "versions", "upload",
           "-c", path, "--message", f"develop {sha}"]
    subprocess.run(cmd, cwd=root, env=env, check=True, timeout=360)
    records = [json.loads(line) for line in output.read_text().splitlines()]
    record, = [item for item in records if item["type"] == "version-upload"]
    require(record["worker_name"] == worker, "unexpected Worker")
    version = str(UUID(record["version_id"]))
    origin = record["preview_url"]
    pattern = rf"https://{version[:8]}-{worker}\.[a-z0-9-]+\.workers\.dev"
    require(re.fullmatch(pattern, origin), "unexpected preview host")
    return version, origin


def smoke(group, origin, sha):
    for attempt in range(4):
        try:
            subprocess.run(["node", HERE / "smoke.cjs", group, origin, sha], env=public_env(),
                           check=True, timeout=65)
            return
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            if attempt == 3:
                raise
            time.sleep(10)


def revision(group):
    req = Request(LIVE[group] + "/revision.txt", headers={"User-Agent": "VibeDocs-Deployment/1.0"})
    with urlopen(req, timeout=20) as response:
        sha = response.read(64).decode().strip()
    require(re.fullmatch("[0-9a-f]{40}", sha), "invalid live revision")
    return sha


def record(label, versions):
    line = label + " " + ", ".join(f"{key} {value}" for key, value in versions.items())
    print(line, flush=True)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
            print(line + "\n", file=summary)


def verify_live(versions, sha):
    for group in SITES:
        require(deployment(group) == versions[group], f"unexpected active version for {group}")
        smoke(group, LIVE[group], sha)


def restore(previous, candidates, touched, old_sha):
    errors = []
    for group in reversed(touched):
        try:
            active = deployment(group)
            if active != previous[group]:
                require(active == candidates[group], "refusing to overwrite an unrelated deployment")
                deployment(group, previous[group])
        except Exception as error:
            errors.append((group, str(error)))
    require(not errors, f"manual recovery required: {errors}")
    verify_live(previous, old_sha)
    record("Restored", previous)


class RehearsalFailure(Exception):
    """Simulated interruption after publishing the handbook."""


def switch(previous, candidates, old_sha, sha, rehearse):
    touched = []
    try:
        for group in SITES:
            current(sha)
            require(deployment(group) == previous[group], "active Worker changed")
            touched.append(group)
            deployment(group, candidates[group])
            if rehearse:
                smoke(group, LIVE[group], sha)
                raise RehearsalFailure()
        verify_live(candidates, sha)
        record("Published", candidates)
    except BaseException as error:
        if touched:
            restore(previous, candidates, touched, old_sha)
        if not isinstance(error, RehearsalFailure):
            raise


def main(root, mode):
    require(mode in ("rehearse", "publish"), "unknown mode")
    sha = os.environ["GITHUB_SHA"]
    current(sha)
    previous = {group: deployment(group) for group in SITES}
    record("Previous", previous)
    old_sha = revision("manual")
    require(old_sha == revision("handbook"), "existing versions disagree")
    print("Source", sha, "previous revision", old_sha, flush=True)
    candidates = {}
    for group in SITES:
        version, origin = upload(root, group, sha)
        candidates[group] = version
        smoke(group, origin, sha)
    record("Candidates", candidates)
    switch(previous, candidates, old_sha, sha, mode == "rehearse")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), sys.argv[2])
