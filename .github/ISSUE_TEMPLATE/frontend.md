---
name: Frontend issue
about: Report a bug or request a change in the frontend (frontend/ and client/)
title: "[frontend] "
labels: frontend
---

## Problem / What happened

<!-- Describe the problem or the change you want. Include screenshots or recordings if helpful. -->

## Expected behavior

<!-- What should happen instead? -->

## Steps to reproduce

1.
2.
3.

## Affected area

<!-- Check all that apply. -->

- [ ] `frontend/` — pages
- [ ] `frontend/` — components
- [ ] `client/` — API client / types
- [ ] Other (please describe):

## Environment

- Commit / branch:
- `node --version`:
- Browser (name and version):
- OS:

## Definition of Done

- [ ] `npm ci` succeeds in `frontend/`
- [ ] `npm run lint` passes in `frontend/`
- [ ] `npm run typecheck` passes in `frontend/`
- [ ] `npm test` passes in `frontend/`
- [ ] `npm run build` succeeds in `frontend/`
- [ ] `PROGRESS.md` entry added
- [ ] PR description includes `Closes #<this issue>`

---

_See [CONTRIBUTING.md](https://github.com/DepRadarOrg/DepRadar/blob/main/CONTRIBUTING.md) before starting, and report security issues privately per [SECURITY.md](https://github.com/DepRadarOrg/DepRadar/blob/main/SECURITY.md)._