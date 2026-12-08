# inklkunn RFCs

Design records for inklkunn, one per subsystem or decision. This directory follows the ecosystem's
**RFC lifecycle policy** ([`done/000-rfc-lifecycle-policy.md`](done/000-rfc-lifecycle-policy.md),
adopted 2026-10-24), **5-folder variant**: the architect (design) and the dev team (implementation) are
distinct roles, so "the design is settled" (`accepted/`) is a real event separate from "the work
shipped" (`done/`).

The **roadmap, milestones, release cycles and the RFC priority and order** live in
[`../ROADMAP.md`](../ROADMAP.md). This file is the **index**: it lists every RFC by state. The folder is
the source of truth for state; a file's Status field is kept consistent with its folder.

## Folders

```
rfcs/
  README.md      ← this index
  proposed/      ← open for review (implementer should not yet start)
  accepted/      ← design settled; implementer may start; not yet shipped
  done/          ← shipped
  archive/       ← withdrawn or superseded
  handoffs/      ← companion execution docs, under handoffs/NNN-slug/; their state follows the RFC
```

## Pipeline (from the roadmap)

The planned order is `../ROADMAP.md` §7. **RFCs 001 and 010 are done** (implemented in M0, review requests v2
approved by the owner on 2026-10-28); 001's follow-on handoff (IS-7) is done and approved (2026-10-29) and 010's first re-baseline
ran at prikk 0.55.0 on 2026-10-29 (nothing changed; the floor stays 0.54.0). **RFCs 002 and 003 are accepted** (2026-10-27): 002's handoff is assignable
now; 003's T1–T3 are startable now and T4 onward after 002's T2. **RFC 004 is accepted** (2026-10-28); its
handoff is assignable after 003's T1 – T4 are approved (its T1–T2 may start now: 002's T5 has landed). RFCs 005–009 are reserved
subjects not yet written: 005 knowledge layer
(M3), 006 governance and moderation (M4), 007 interchange and API (M5), 008 the planeter module (joint),
009 real-time co-editing (deferred).

| # | RFC | Serves | State |
|---|---|---|---|
| 001 | [Foundations: the workspace and its gates, the storage driver, and the wiki repository layout](done/001-foundations.md) | M0 → M1 | **done** 2026-10-28 (approved after review; handoff review request v2); follow-on handoff (verification verdicts under a memory ceiling, IS-7) **done and approved 2026-10-29**; follow-ups V1, V2 before 003's T4 badge |
| 002 | [Identity, keys and signing](accepted/002-identity-keys-and-signing.md) | M0 → M2 (DR-4) | **accepted** 2026-10-27; handoff built and **Conditionally Approved 2026-10-29**; corrections C1 – C11 **done and approved 2026-10-29** (follow-ups F1 – F7 at the steps they name); D-8 ruled (DR-10) |
| 003 | [Read path and rendering](accepted/003-read-path-and-rendering.md) | M1 | **accepted** 2026-10-27; T1 – T9 with every correction and follow-up **approved** (S1 – S4 on 2026-10-31); the 0.1.0 candidate is `95ab12c` |
| 004 | [Proposals: propose, review, accept and seal; re-author a moved base gently; never lose a half-state](accepted/004-proposals.md) | M2 | **accepted** 2026-10-28; T1 – T8 and corrections P1 – P12 built; P2 redone as **P2′** (review of 2026-11-01) before writes are switched on; the sign-in handoff's U1 – U5 built (U1 – U4 conditionally approved, U5 approved), U6 after P2′ |
| 005 | [Knowledge layer, part 1: claim identity, attachment to pages, one change, epistemic state (an investigation)](accepted/005-knowledge-layer-part-1-claim-identity.md) | M3 | **parts 1 and 2 accepted** 2026-10-31; spike C approved; K-T1 – K-T4 **approved** 2026-11-01; K-T5 on after 0.2.0 |
| 006 | [Governance and moderation: rules a wiki can read and change, and moderation that hides without erasing](accepted/006-governance-and-moderation.md) | M4 (0.4.0) | **accepted** 2026-11-19 (Q-1 – Q-5 as recommended); handoff `handoffs/006-governance-and-moderation/governance-handoff-v1.md` |
| 007 | [Interchange and API: a wiki that comes in with its history, and leaves with it](accepted/007-interchange-and-api.md) | M5 (0.5.0) | **accepted** 2026-11-26 (Q-1 – Q-5 as recommended, with eight refinements from the philosophy check); handoff `handoffs/007-interchange-and-api/interchange-handoff-v1.md` |
| 011 | [Attachments and the content origin: imported images that show, and can be taken down](accepted/011-attachments-and-the-content-origin.md) | 0.6.0 | **accepted** 2026-11-28 (Q-1 – Q-4 as recommended, after three checks against the owner's philosophy, the last an independent review); handoff `handoffs/011-attachments-and-the-content-origin/attachments-handoff-v1.md` |
| 012 | [Backup, restore and observability: a server that can be kept, and says how it is](accepted/012-backup-restore-and-observability.md) | 0.6.0 | **accepted** 2026-11-28 (Q-1 – Q-4 as recommended, after the same three checks); handoff `handoffs/012-backup-restore-and-observability/operations-handoff-v1.md` |
| 013 | [Permanent removal and account deletion: a wiki that can forget, and says what it cannot](accepted/013-permanent-removal-and-account-deletion.md) | 0.7.0 | **accepted** 2026-12-08 (Q-1 – Q-6 as recommended, after three checks against the owner's philosophy, two by independent reviews); handoff `handoffs/013-permanent-removal-and-account-deletion/removal-handoff-v1.md` |
| 010 | [Upstream tracking and supply-chain maintenance](done/010-upstream-and-supply-chain-maintenance.md) | all | **done** 2026-10-28 (approved after review); its procedures run at every release and re-baseline |

## Current state

| State | RFCs |
|---|---|
| Proposed | *(none)* |
| Accepted | [005 part 1](accepted/005-knowledge-layer-part-1-claim-identity.md), [005 part 2](accepted/005-knowledge-layer-part-2-claims-evidence-views.md) — accepted 2026-10-31; [002](accepted/002-identity-keys-and-signing.md), [003](accepted/003-read-path-and-rendering.md) — accepted 2026-10-27; [004](accepted/004-proposals.md) — accepted 2026-10-28; [011](accepted/011-attachments-and-the-content-origin.md), [012](accepted/012-backup-restore-and-observability.md) — accepted 2026-11-28; [013](accepted/013-permanent-removal-and-account-deletion.md) — accepted 2026-12-08 |
| Done | [000 — RFC lifecycle policy](done/000-rfc-lifecycle-policy.md) (adopted 2026-10-24); [001](done/001-foundations.md), [010](done/010-upstream-and-supply-chain-maintenance.md) (M0, approved 2026-10-28) |
| Archived | *(none yet)* |
