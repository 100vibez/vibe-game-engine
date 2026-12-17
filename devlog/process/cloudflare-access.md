# Cloudflare access for documentation

Use this runbook with the [branch and host map](workers-deployment.md).
Local sign-in and GitHub Actions use different identities. A successful login
on a maintainer's machine gives a hosted runner no access.

## Sign in locally

Use Node.js and npm in a trusted checkout. The commands below use the Wrangler
version tested for this design. Check the [CLI reference](https://developers.cloudflare.com/workers/wrangler/commands/general/)
before changing versions. First check whether the intended account is already
available.

```sh
npx --yes wrangler@4.176.0 whoami
```

If signed out or expired, use device authorization with the system keychain.

```sh
npx --yes wrangler@4.176.0 login --device --use-keyring \
  --scopes account:read user:read zone:read workers_scripts:write workers_routes:write
npx --yes wrangler@4.176.0 whoami
```

Complete the prompt in the Cloudflare dashboard before the code expires.
If it expires, start a new login. The device flow avoids the local callback
listener. If the keychain is unavailable, resolve that first. Keep codes,
authorization links, tokens and raw identity output out of source, logs,
screenshots, tickets and chat.

The requested grants cover identity, account and zone lookup, Worker scripts
and Worker routes. A refresh grant allows renewal. OAuth grants can cover
other Workers accessible to the signed-in user. Restrict changes to the
documented names and stop on a conflicting binding. See the
[authorization model](https://developers.cloudflare.com/workers/authorization/).

## Verify before provisioning

1. Confirm the account in `whoami` matches the dashboard account containing
   the active `vibe-engine.com` zone. When several accounts are available,
   select the verified account with `CLOUDFLARE_ACCOUNT_ID`.
2. In Workers & Pages, compare existing Worker names, custom domains and
   zone routes against the host map. Check for wildcard routes too. Inspect
   DNS records in the dashboard before adding any custom domain. An empty
   public lookup alone cannot establish that the name is free.
3. Stop on any collision. Never replace an unrelated Worker, wildcard, DNS
   record or apex binding. Bootstrap the development pair first under a
   separately reviewed deployment change. Creating a Worker requires creation
   rights. Binding a custom domain requires Worker edit access and Workers
   Routes Write on the affected zone.
4. Record the date, zone, checked names and outcome on the deployment issue.
   Keep changing account state out of the handbook. Confirm the HTTPS
   certificate and test both hosts after binding.

## Configure unattended publishing

After the Workers exist, create one deployment identity for each environment.
Follow [Cloudflare's GitHub Actions guidance](https://developers.cloudflare.com/workers/ci-cd/external-cicd/github-actions/)
and the [per-Worker permissions](https://developers.cloudflare.com/workers/authorization/workers/).
Grant Editor only on the two existing Workers for that environment. Keep
domain setup and Worker creation outside the routine publish job. Never give
a deployment token account-wide script write just to satisfy a failing check.

Configure branch restrictions and approval rules in repository settings
before adding credentials. Use the environment names in the host map. For
example, after reviewing the development environment, run these commands
from the repository root in an interactive terminal.

```sh
gh variable set CLOUDFLARE_ACCOUNT_ID --env docs-next --body "$CLOUDFLARE_ACCOUNT_ID"
gh secret set CLOUDFLARE_API_TOKEN --env docs-next
gh secret list --env docs-next
```

Enter the token at the hidden prompt. Confirm that the account ID is set
before running the first command. Repeat for `docs-production` with its own
token only after main is protected. Test read access to the intended pair and
denial on the other pair. Verify the policy in the dashboard and exercise an
approved development upload before enabling automatic deployment.

## Recover or revoke

- **Expired local login** — repeat device sign-in. Use
  `npx --yes wrangler@4.176.0 logout` to end the local session when retiring
  a machine. Revoke the grant in Cloudflare if the machine is unavailable.
- **Permission denied** — check the selected account, target Worker, branch
  rule, token expiry and environment. A route change needs a separate setup
  action. Keep the existing deployment serving during investigation.
- **Routine rotation** — create a replacement with the same limited scope,
  update the environment secret, verify the intended deployment and revoke
  the old token. Record the rotation date and environment.
- **Possible disclosure** — revoke the affected credential immediately,
  suspend the affected deployment job, review audit events and version IDs,
  then replace and verify the credential. Follow the
  [rollback procedure](workers-deployment.md#deploy-and-recover) if needed.
