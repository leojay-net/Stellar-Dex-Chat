# Contributing

## Picking up an issue

Issues are picked up in the open, so work is not duplicated:

1. Comment on the issue to claim it, saying briefly how you plan to approach it.
2. Wait for a maintainer to assign the issue to you before opening a pull request. If it is already assigned or claimed, pick another issue or ask first.
3. Keep the work scoped to the issue's acceptance criteria: one issue and one logical change per pull request. File a separate issue for unrelated cleanups instead of folding them in.
4. Link the issue in the pull request description. Use a closing keyword such as `Fixes #123` only when the pull request delivers everything the issue asks for; otherwise reference it without a closing keyword (for example `Refs #123`) and say what remains.

## Branch Naming

Branches follow this pattern:
<your-username>/<type>/<short-description>

`<type>` is one of:

- `feat/` — new feature
- `fix/` — bug fix
- `chore/` — maintenance, tooling, dependencies
- `docs/` — documentation only
- `refactor/` — code change that isn't a fix or a feature
- `test/` — adding or fixing tests

If your branch addresses one or more issues, include the issue number(s) in the description:
feat/issues-986-987-988-frontend-accessibility

fix/issue-966-fee-calculation-overflow

## Commit Message Format

Commits follow [Conventional Commits](https://www.conventionalcommits.org/):
<type>(<scope>): <description>

`<type>` must be one of:

- `feat` — new feature
- `fix` — bug fix
- `docs` — documentation only
- `style` — formatting, no code meaning change
- `refactor` — code change that isn't a fix or a feature
- `perf` — performance improvement
- `test` — adding or fixing tests
- `build` — build system or dependencies
- `ci` — CI configuration
- `chore` — anything else maintenance-related
- `security` — security fix

`<scope>` is optional and usually the area touched, e.g. `frontend`, `contract`.

Reference issue numbers in the description when relevant:
feat(frontend): add CSV export button to AuditTable

fix(contract): integer overflow in fee calculation for large deposits #966

docs: add CONTRIBUTING.md with branch and commit conventions

A breaking change is marked with `!` after the type/scope:
feat(contract)!: change withdrawal function signature

### Commit trailers

Do not add `Co-Authored-By` trailers for AI assistants (for example `Co-Authored-By: Claude <noreply@anthropic.com>`) or any other AI-assistant attribution to commit messages. Commits credit the human author only; this applies to every commit, amend, rebase, squash and merge message. A deliberate `Co-Authored-By` for a human who genuinely pair-programmed is fine and must not be removed. The [`.husky/commit-msg`](.husky/commit-msg) hook strips AI trailers locally as a backstop, and the auto-merge workflow strips them from squash-merge messages, but do not write them in the first place.

## Required checks

Run the checks for each area your pull request touches, and list the commands you ran and their outcome in the pull request test plan.

Contracts (`Dechat/stellar-contracts`):

```bash
cargo test
cargo clippy --all-targets --all-features -- -D warnings
stellar contract build
```

Keep the contract WASM under 125 KB.

Frontend (`Dechat/dex_with_fiat_frontend`):

```bash
pnpm typecheck
pnpm lint
pnpm test:unit
pnpm build
```

For a documentation-only change, say so in the test plan instead of claiming code checks.

## Repository conventions

- **Review ownership:** the contracts and the frontend have different maintainers. Say in the pull request body which of the two your change touches so the right people are pulled in.
- **Pull request descriptions:** include a test plan listing the commands actually run and their outcome, plus anything a reviewer must verify by hand. [`pull_request_template.md`](.github/pull_request_template.md) shows the expected shape.
- **Generated files are not source:** do not hand-edit or commit build output (`.next/`, `target/`, `*.wasm`, `tsconfig.tsbuildinfo`). If a generated file is already tracked and looks wrong, mention it in the pull request rather than deleting it drive-by.
- **Scope:** one logical change per pull request. Unrelated cleanups get their own issue and pull request, however small they look.

## Documentation

- [Testing Guide](docs/testing.md) - Use this as the entry point for unit, E2E, and contract testing
- [Glossary](docs/glossary.md) - Use the project glossary for consistent terminology in docs, contracts, and frontend

## Pull Request Checklist

Before opening a PR:

- [ ] Branch name follows the format above
- [ ] Pull request links the issue, and any closing keyword matches the work actually delivered
- [ ] One logical change only, scoped to that issue
- [ ] Required checks for the area touched were run and listed in the test plan (or the change is documentation-only and says so)
- [ ] Commit messages follow the format above
- [ ] PR description links the issue(s) it closes (`Closes #123`)
- [ ] `npx lint-staged` runs clean (this also runs automatically on commit)
- [ ] Tests pass locally
- [ ] No unrelated files included in the diff


