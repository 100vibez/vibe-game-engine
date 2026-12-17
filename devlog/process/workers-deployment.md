# Documentation deployments on Cloudflare Workers

Deployment plan for [#1077](https://github.com/100vibez/vibe-game-engine/issues/1077).
The [existing book](docs-delivery.md) stays available during adoption. Reserve
`vibe-engine.com` for the future product website and `next.vibe-engine.com`
for its development preview.

## Which revision goes where

| Event | Manual | Engineering handbook | Publication |
|---|---|---|---|
| Pull request | Review artifact | Review artifact | No Cloudflare credentials or public URL |
| Push to protected `develop` | `docs-next.vibe-engine.com` | `dev-next.vibe-engine.com` | Automatic after checks |
| Push to protected `main` | `docs.vibe-engine.com` | `dev.vibe-engine.com` | Reviewed promotion after checks |

Treat the development hosts as public. Mark every page with **Development**
and its revision. Send `X-Robots-Tag: noindex` across both development hosts.
Use access controls if review ever needs confidentiality. Reserve the production
hosts until the first approved release. Do not silently point them at develop.

Use four independent static Workers. Pair `vibe-docs-next` and `vibe-dev-next`
in the GitHub environment `docs-next`. Pair `vibe-docs` and `vibe-dev` in
`docs-production`. A deployment always records both Worker version IDs.
The two Workers do not switch atomically.

## Build and verification

1. Build on a clean checkout of the event SHA with read-only repository access.
   Run the book and site checks, external guide checks, release report fixtures,
   package tests and version rehearsal. Run them on documentation-only changes
   too. Reuse the locked site dependencies and build rustdoc at that SHA.
2. Render for the intended host pair. The existing Pages bundle assumes one
   host and a repository prefix. Give each collection its own origin. Publish
   the manual at the root of its host with rustdoc under `/api/`. Publish the
   handbook at the root of its own host. Give each a root landing page,
   `404.html`, `revision.txt`, Markdown index, route manifest and search index.
   Keep the manual task export and handbook history on their respective hosts.
3. Replace relative links between collections with explicit sibling origins
   from the same environment. Audit canonical links, Markdown, task URLs,
   sidebar links, version selection, search results and error recovery. Keep
   GitHub source URLs pinned to the build SHA. Preserve existing Pages links
   with the book until a separate reviewed redirect map passes fragment tests.
4. Serve the two directories on distinct test origins using the intended
   [HTML routing](https://developers.cloudflare.com/workers/static-assets/routing/advanced/html-handling/).
   Test root, directory indexes, explicit HTML links, missing pages, relative
   assets, keyboard search and a cross-host backlink. Check that the manual
   never indexes handbook records. Test without JavaScript and at phone width.
5. Produce two static archives and a manifest containing the repository,
   event, source branch, commit SHA, both origins, version, tool versions and
   SHA-256 digests. Retain the successful build run ID. Publish only the
   verified archives for that environment. Keep release archives and manifests
   in durable storage beyond the current 30-day CI retention.

## Build the development pair locally

Follow the [candidate build](docs-delivery.md#rehearse-locally) through
`scripts/docs_package.py`. From the same checkout run

```sh
python3 -B scripts/test_docs_workers.py
python3 -B scripts/docs_workers.py
```

The packager checks the revision, creates independent copies and crawls local
links before replacing `target/workers`. It leaves the Pages candidate intact.
The directory contains `manual.zip`, `handbook.zip`, their extracted trees and
`manifest.json`. A local manifest records a local build and has no Actions run
ID. Only use these outputs for inspection. No upload or DNS change occurs.

From `target/workers`, create a local Wrangler configuration for each site.
Use a different terminal for each value of `site` and `port`.

```sh
site=manual port=8787
# For the second terminal use site=handbook port=8788
cat > "$site.json" <<EOF
{
  "name": "local-$site",
  "compatibility_date": "2026-01-01",
  "assets": {
    "directory": "./$site",
    "html_handling": "auto-trailing-slash",
    "not_found_handling": "404-page"
  }
}
EOF
npx --yes wrangler@4.176.0 dev --local --config "$site.json" \
  --port "$port" --inspector-port "$((port + 1000))"
```

Visit both roots on localhost. Try Ctrl+K from a nested page on each site.
Check that a manual result stays on port 8787 and a handbook result stays on
8788. Inspect the sibling link in the chapter list. It targets the public
development hostname, so substitute the other local origin for offline tests.
Check `/revision.txt` against HEAD, a missing path for HTTP 404 and the
`X-Robots-Tag` response header on both sites. On the manual, open
`/reference/api.html` and follow the Rust API link.

## Operate the development pipeline

[Publish development documentation](https://github.com/100vibez/vibe-game-engine/actions/workflows/docs-next.yml)
runs only from develop. Set up the [environment credentials](cloudflare-access.md#configure-unattended-publishing)
first. Leave the repository variable `DOCS_NEXT_AUTO` unset for initial setup.
Check the token policy for Editor access to only the two development Workers.
Never enable automatic publication if that isolation cannot be confirmed.

1. Run the workflow on develop with **rehearse**. From the repository root,
   use `gh workflow run docs-next.yml --ref develop -f mode=rehearse`.
   It waits up to 30 minutes for the successful CI and Documentation
   candidates push runs. It verifies the manifest and ZIP contents before
   the deployment step receives the token.
2. The rehearsal uploads and checks both version previews, then briefly
   switches the public development handbook. It simulates an interruption
   before switching the manual, restores the old handbook and verifies the
   original pair. Check the previous, candidate and restored IDs in the run
   summary. A skipped job does not count as a rehearsal.
3. After recovery is verified, use
   `gh workflow run docs-next.yml --ref develop -f mode=publish`.
   Check the [manual](https://docs-next.vibe-engine.com/) and
   [handbook](https://dev-next.vibe-engine.com/) and both revision files.
   Enable subsequent develop pushes with
   `gh variable set DOCS_NEXT_AUTO --body true`. To pause new automatic
   switches, set the variable to `false`. This leaves manual runs available.

The workflow serializes runs. Superseded commits fail the head check before
a switch. If develop advances between switches, the job attempts recovery.
Avoid cancelling a job during the switch. If the runner disappears, an API
request times out or recovery fails, inspect both active version IDs in
Cloudflare. Use the previous IDs from the summary to restore the pair under
the [recovery procedure](#deploy-and-recover). Investigate any unrelated
deployment before replacing it. Recheck both revisions and searches.

Run `python3 -B tools/docs-deploy/test_deploy.py` for offline failure tests.
The deployment tools use a locked npm install with lifecycle scripts disabled.
Only the two development Worker names are supported. Routine publication
does not edit routes, DNS, production hosts or the existing Pages book.

## Deploy and recover

Deploy in a separate job on a fresh runner. Do not execute code from a
downloaded artifact. Use a reviewed, pinned CLI and configuration. Verify
the producing workflow, repository, push event, ref, SHA, successful checks,
expected host pair and both digests before using credentials. Reject archives
with unsafe paths, symlinks or unexpected files. Never promote a PR artifact.

Serialize deployments per environment. Cancel superseded builds, but let an
active switch finish or roll back. Recheck the branch head immediately before
switching so a queued stale job cannot overwrite newer content. A rollback is
an explicit, separately authorized selection of a previously verified pair.

1. Save both current version IDs. Upload both candidates and test their preview
   URLs before routing traffic. Disable any alternate public production URL
   that would bypass publication review.
2. Switch the handbook and manual in sequence. Check both revision files,
   the Play fragment, exact requirement lookup, manual search, a downloadable
   task, an API symbol and a missing URL from outside the account. Allow a
   bounded interval for propagation. Record results with the two new IDs.
3. If either switch or check fails, restore both prior versions using the
   [Workers rollback procedure](https://developers.cloudflare.com/workers/configuration/versions-and-deployments/rollbacks/).
   Recheck both revisions and searches. During the first rollout there may
   be no prior Worker. Withdraw the new bindings and leave the book online.
   Keep the previous archives for recovery if a version is unavailable.

## Access and first release

Use the [Cloudflare access runbook](cloudflare-access.md) for sign-in,
account checks, token setup, rotation and revocation.

- A maintainer uses local Cloudflare OAuth for initial setup and inspection.
  Store the login in the OS keychain. Check account identity and zone ownership
  before provisioning. Never copy a personal OAuth session into CI.
- Create the four Workers and bind their [custom domains](https://developers.cloudflare.com/workers/configuration/routing/custom-domains/)
  during setup. Check DNS conflicts first. Keep routine deployments separate
  from DNS, domain bindings, account administration and token creation.
- Give each environment its own `CLOUDFLARE_API_TOKEN` secret and
  `CLOUDFLARE_ACCOUNT_ID` variable. Scope deployment access to the matching
  [individual Workers](https://developers.cloudflare.com/workers/authorization/workers/).
  Test that development credentials cannot update production. Stop if that
  isolation cannot be enforced. Revoke and replace compromised credentials.
- Restrict [GitHub environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)
  to their named branches. Require a release owner for production. Review
  workflow changes before merging, including changes to scripts run by jobs
  with credentials. Keep secrets out of build jobs, logs and artifacts.

Start with develop. Rehearse a failed switch and restore the previous pair
before enabling automatic development deployments. Keep production disabled
until the maintainer completes the [first release setup](../releases/1.0/rehearsal.md).
Protect main and verify the release evidence on its exact SHA. Bind the release
tag to that commit, retain the immutable version and require approval before
changing either production host. A tag alone never triggers deployment.
