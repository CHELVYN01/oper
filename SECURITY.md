# Security Policy

Oper moves chats and files directly between devices, so security bugs matter a lot.

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's private reporting instead:
**Security → Report a vulnerability** on this repository.

Include what you found, how to reproduce it, and the impact. You'll get a reply as soon as possible.

## Scope

- Discovery (mDNS) spoofing or poisoning
- Sending without pairing, pairing bypass, MITM of the TLS session
- Path traversal / overwriting files on the receiver
- Bypassing the Accept/Decline prompt
- Crashes or resource exhaustion from malformed network input

## How we test

Every pull request runs an automated security pipeline — pentest suite, dependency audits
(RustSec, npm), secret scanning and CodeQL. See [`docs/security/pentest-plan.md`](docs/security/pentest-plan.md).
