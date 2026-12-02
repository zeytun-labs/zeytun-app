# Release notes

Every version needs a `v<version>.md` here before it is bumped. `make version`
(run by the pre-commit hook, CI, and the release workflow) fails without one.

The file is used twice:

- as the body of the GitHub release, and
- as `notes` in the updater's `latest.json`, which the in-app update dialog shows.

Write for users, not for reviewers: what they will notice, in plain language,
grouped under `## New`, `## Improved`, and `## Fixed` (skip empty groups), with
a link to the pull request at the end of each line. Leave out internal changes
users can't see (refactors, CI, tests).
