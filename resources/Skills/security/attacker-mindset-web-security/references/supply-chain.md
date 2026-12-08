# Supply Chain & Infrastructure Takeovers

OWASP A03:2025 Software Supply Chain Failures. Attackers go after the code you
install, not the code you write.

---

## Typosquatting and slopsquatting

**Typosquatting:** packages named like popular ones (`reqeusts`, `cross-env.js`,
`expres`). **Slopsquatting:** attackers register names that LLMs *hallucinate*.
Spracklen et al. (USENIX Security 2025, arXiv:2406.10279) generated 576,000 code
samples with 16 LLMs and found an average hallucinated-package rate of at least
5.2% for commercial models and 21.7% for open-source models, with 205,474 unique
hallucinated names.

**Defender test:**
```bash
# Does every dependency exist, and is it the one you meant?
python3 ../vibe-coded-app-audit/scripts/audit.py . --online      # flags package.json deps missing from npm
npm view <name> time.created repository.url maintainers          # brand-new + no repo + 1 maintainer = suspicious
pip index versions <name>; pip download <name> --no-deps -d /tmp/x   # inspect before installing
```

Fix: remove packages you can't vouch for; pin exact versions with a lockfile
(`npm ci`, `pip install --require-hashes -r requirements.txt`); review new
dependencies in PRs; prefer well-known packages with history.

**Verify:** CI step that runs the existence check and `npm audit --audit-level=high` / `pip-audit` and fails the build.

## Dependency confusion

If the project uses internal package names (`@acme/utils` from a private
registry, or unscoped `acme-utils`), an attacker publishes the same name with a
higher version to the public registry; misconfigured resolvers prefer it.

```ini
# FIXED (.npmrc): scope pinned to the private registry
@acme:registry=https://npm.acme.internal/
# Own the scope on the public registry too (register @acme on npmjs.com).
```

```ini
# FIXED (pip): don't mix --extra-index-url for private names; use a single proxy index (Artifactory/Nexus/devpi)
# that serves private names and proxies public ones, plus hashes in requirements.
```

**Verify:** `npm config get @acme:registry` points at the private registry; lockfile `resolved` URLs for internal packages point at it.

## Malicious install scripts

npm `preinstall`/`install`/`postinstall` scripts run arbitrary code on
`npm install` (credential theft from `~/.npmrc`, env vars, SSH keys). Python
`setup.py` runs on sdist install.

```bash
npm ci --ignore-scripts                     # in CI, then explicitly run needed builds
npm query ':attr(scripts, [postinstall])'   # list deps that have postinstall scripts (npm >= 8.16)
pip install --only-binary=:all: -r requirements.txt   # wheels only: no setup.py execution
```

Also: protect CI (pinned action SHAs, not tags: `uses: actions/checkout@<sha>`;
least-privilege `permissions:`; no secrets on `pull_request_target` from forks).

**Verify:** CI config uses `--ignore-scripts` (with an allow-list) and actions pinned by SHA.

## Subdomain takeover

A DNS record (usually CNAME) still points at a deprovisioned third-party
resource — e.g. `docs.example.com CNAME example.github.io`, a deleted Heroku
app, an S3 bucket, an Azure app — and an attacker claims that resource name, then
serves content (phishing, cookie theft for `.example.com` cookies) on your subdomain.

**Defender test (own domains only):**
```bash
dig +short CNAME docs.example.com          # points at a provider?
curl -sI https://docs.example.com          # provider "no such app/bucket/site" page = dangling
```
Enumerate your own zone from your DNS provider's export, not by brute force
against others. Fingerprints of claimable services: https://github.com/EdOverflow/can-i-take-over-xyz

Fix: delete DNS records **before** deprovisioning the resource; inventory all
records; scope cookies to the exact host instead of `.example.com`.

**Verify:** no CNAME in the zone export points at a resource that returns a provider "not found" page.
