<!-- SPDX-License-Identifier: MPL-2.0 -->
# Security Policy

## Reporting a vulnerability

Please report vulnerabilities privately. Do not open a public issue.

1. Use GitHub's private reporting: [Report a vulnerability](https://github.com/hyperpolymath/ijson-jcs/security/advisories/new).
2. If you cannot use GitHub, email j.d.a.jewell@open.ac.uk. This mailbox is not encrypted, so keep exploit detail out of the first message and ask for a secure channel.

## What to include

- The affected version or commit.
- A minimal input or steps that reproduce the problem.
- The impact you expect (for example a validation bypass, a non-canonical output, a crash or a hang on crafted input).

## What to expect

| Step | Target |
|---|---|
| Acknowledgement | within 48 hours |
| Triage and severity | within 7 days |
| Status updates | at least every 7 days until fixed |

Fixes are published as a patch release with a GitHub security advisory. Credit is given to the reporter unless they ask otherwise.

## Scope

In scope: the `ijson-jcs` crate and CLI in this repository, including I-JSON (RFC 7493) validation and JCS (RFC 8785) canonicalisation, and its release artefacts.

Out of scope: vulnerabilities in third-party dependencies (report those upstream; tell us if we should update), and the other estate repositories (use each repository's own policy).

## Supported versions

The latest release and `main` receive security fixes.
