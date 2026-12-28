# Security Policy

## Supported versions

Security fixes are provided for the **latest release only**. Please update to
the newest version before reporting an issue.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report privately through GitHub:
[Report a vulnerability](https://github.com/platzhersh/openehr-explorer/security/advisories/new).

Include the affected version, your operating system, and steps to reproduce.

## What to expect

- Acknowledgement within **7 days**.
- An initial assessment within **14 days**.
- A fix or mitigation in the next release for confirmed issues, and credit in
  the release notes if you want it.

This is a volunteer-maintained open source project, so these are targets, not
guarantees.

## Scope

openEHR Explorer is a desktop client. Credentials for server profiles are stored
in the OS keychain (see ADR-0015). Reports about the app, its updater, and its
release artifacts are in scope. Vulnerabilities in the openEHR servers you
connect to (EHRBase, Better Platform, ...) should go to their maintainers.
