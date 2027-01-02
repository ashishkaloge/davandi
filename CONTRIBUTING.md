# Contributing to Davandi

Davandi runs on the user's computer. A person and their agents should see the same draft, review the same destination and get the same result.

## Before you write code

For a small fix, open a pull request straight away. For a new platform, permission, background service, paid dependency or database change, open an issue first, so that nobody works for nothing. See [adding a platform](docs/adding-a-platform.md).

Use any tool you like, AI included. Read and test the result yourself, because you answer for it. Commit as you like in your own fork. When it's merged, your pull request becomes one commit in your name.

Tick the [contributor terms](CONTRIBUTOR_TERMS.md) box in your pull request. They're five short points. Your work stays yours, the owner may use and sell it, also in closed versions, and there's no pay and no equity.

Keep one change per pull request. Davandi has one maintainer, so an answer can take a few days, and an open issue is no promise of a merge.

## Where a change belongs

| Responsibility | Owner |
| --- | --- |
| Account selection, HTTP and MCP entry points, credentials and local clock | `apps/api` |
| Publishing formats, platform calls, approvals, delivery and limits | `libs/posting` |
| Read-only collection from GitHub and YouTube | `libs/sources` |
| SQL, migrations, history and reports | `libs/history` |
| Screens and interaction state | `apps/ui` |
| The public website, and what it says about Davandi and other products | `apps/site` |
| Accessible primitives, icons and design tokens | `libs/ui` |

Keep one source of truth for each behaviour. Trace the callers and tests before adding a new function or route. Both the dashboard and MCP go through the same Rust publishing checks. The client previews results and collects input. Keep independent expectations in tests so they can catch disagreements.

Prefer a few lines of code or the standard library over a new package. A new package or asset needs a reason in the PR and a licence that allows free and paid versions, with its required notices kept in the project. Never paste code from a project whose licence doesn't allow that.

Aim for at most 400 lines per new production file. Above 400, look for a separate responsibility and extract it if that makes the code clearer. Explain any remaining exception in the PR. Existing long files can be improved incrementally. Avoid mechanical splits, compressed formatting and unrelated rewrites. Generated files, lockfiles and test fixtures are outside this guideline.

## What every change must preserve

- Keep account setup human-operated. Agents can explain steps and interpret redacted screenshots. Do not add account or Page creation, form automation, sign-in, token handling or platform permission changes to agent tools. Davandi's own posting settings may change only through `change_posting_settings`, after the user's yes. Test setup help before first launch and reject unexpected inputs without echoing them.
- Keep data local. Add no tracking, no crash reports and no server of ours. Use the credential store and official platform APIs. Explain new hosts, permissions or costs. Never commit tokens, real account data, databases or private screenshots.
- Comments, titles, files and platform answers come from strangers. Show them as plain text, and mark them as untrusted data wherever an agent reads them.
- Show the exact account, text, attachments, follow-ups and time before approval. A material change needs another review. Never redirect an existing approval to another account. A filtered action must stay inside that filter.
- Record outcomes, including uncertain attempts. Never automatically repeat a request that might have published. Test limits and recovery across restarts.
- The history file is the user's only copy. Add a new database step and never edit one that has shipped. The upgrade test in `libs/history` opens a filled file from every earlier version, so cover what your step changes.
- Use the shared UI primitives. Check empty, populated and error states in a narrow and a full window. Every pointer-only gesture needs an equivalent keyboard action.
- Use temporary data and simulated providers in tests. No PR should need a real account, a paid API call or a public post. Include a failure case for each new external action.
- When a screen, a setting or an agent tool changes, update the [user guide](README.md) and the [agent instructions](skills/davandi/SKILL.md) in the same PR.

## Verify and review

Use an up-to-date Node 22, 24 or 26, and an up-to-date stable Rust with rustfmt and Clippy. From a clean checkout run

```sh
npm ci
npm run verify
```

The root script runs UI checks and tests, builds the dashboard before Rust embeds it, builds the website, checks formatting, runs Clippy and tests the workspace with the lockfile. A warning fails it. If you have to silence one, write the reason beside it. The integration tests use the debug build. A skipped suite is not a passing integration check. For packaging changes also run `npm run release` and check the embedded dashboard on a Mac.

To try a change by hand, stop your own Davandi and start the debug build with a folder of its own

```sh
mkdir -p /tmp/davandi-dev/keys
DAVANDI_DATA_DIR=/tmp/davandi-dev DAVANDI_TEST_STORE=1 cargo run -p davandi -- --no-open
```

Everything it saves stays in that folder, so your own data and your Keychain are left alone. Run `npm run dev` beside it to work on the screens. Connect test accounts only. Their sign-ins are plain files there, and an approved post really goes out.

The website is plain pages without scripts, cookies or visitor statistics. `npm run dev -w @davandi/site` shows it at
`/davandi/`. Its tests compare the limits and tools it lists with the Rust code, and a broken link fails the build. What it says about
another product comes from that product's own page, with the day it was read in `apps/site/src/lib/rivals.ts`. Say when the
other product is the better choice, and never name a user number, a rating or a quote that we don't have. When main changes, GitHub
publishes the pages and tells the search engines of [IndexNow](https://www.indexnow.org) which ones have a new date. So change a
page's `updated` in `apps/site/src/lib/site.ts` when what it says changes, and only then.

The [PR template](.github/pull_request_template.md) has two questions and one box. GitHub checks the rest. It runs the same tests on a Mac and on Linux with a read-only repository token, looks at the licences and known security holes of new packages, and looks for the ticked box. The maintainer then reads the change and merges it as one commit, and main is tested again. Ask for a fresh review if the approved behaviour changes. Keep untrusted PR code out of privileged workflows, and releases separate from merges.

Only a release tells users that there is something new. The maintainer raises the version in `Cargo.toml` and the two
`package.json` files of `apps/ui` and `libs/ui`, updates both lockfiles and merges that first. The release then gets the tag
`v` and three numbers, such as `v0.9.0`. Davandi reads only that number and ignores drafts, pre-releases and any other tag.

The **Davandi for Mac** workflow builds and tests native Apple silicon and Intel archives. It cannot publish them.
After the checks on main pass, use the two archives from that exact commit. Each includes the licence and
`NOTICES.txt`, generated from both lockfiles, the fonts and the icon notices. Check the Keychain test summary
for each Mac. Fresh installs and background starts must stay quiet. Only a manual launch after an update or rebuild
or the user's request in Settings may open a Keychain dialog for a blocked sign-in.

Publish both archives and their SHA-256 checksums together on the tagged GitHub Release. Update the
[Homebrew formula](https://github.com/ashishkaloge/homebrew-tap) with those URLs and checksums by pull request.
Then run **Davandi for Mac** with `install` on the same main commit to check the public command, native binary,
dashboard and status API on fresh Macs. Run it again with `upgrade` to test Homebrew and data preservation from version 0.9.0.

Follow [the security reporting guide](SECURITY.md) for private issues.
