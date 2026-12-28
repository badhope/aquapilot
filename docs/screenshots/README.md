# Screenshots & promotional assets

This repository tracks only a curated set of images:

- `v2-ui-v0.2.29-{desktop,mobile}-default-rules.png` — default (no-account) acceptance screenshots for the current release (v0.2.29; UI unchanged from v0.2.28).
- `v2-ui-v0.2.29-desktop-guest.png` — guest read-only banner and read-only launch state.
- `v2-ui-v0.2.29-desktop-register.png` — account dialog register tab (username/email/password, no email code).
- `v2-ui-v0.2.29-mobile-account-dialog.png` — mobile signed-in account dialog (390×844, no overflow).
- `aquapilot-sparrow-v0.2.29-public.png` — public PC Place deployment (v0.2.29) after logging in and running a 10 min ASM2d experiment over gzip.
- `01-overview.jpg` … `11-scorecard.jpg` — curated promotional concept images.

Historical verification screenshots (233 files, about 122 MB) and a wider
promotional shortlist are archived outside Git in the local promotion asset
library for marketing and provenance lookups. Older release notes and UI
history still mention the archived filenames as records; those images are not
uploaded to the public repository.

New screenshots produced by acceptance scripts are ignored by the root
`.gitignore`; only explicitly curated current-release or promotional images
should be force-added.
