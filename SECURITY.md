# Security policy

## Reporting a vulnerability

Please do not open a public issue with the details of a vulnerability.
Use **Report a vulnerability** on the repository's
[Security tab](https://github.com/muskec06/edgeslot/security) for a private
report. If that button is missing, open an issue that only asks for a
private contact, without details.

Useful in a report: the version or commit, the architecture and kernel, the
output of `edgeslotd features`, the `slot.toml` involved and the steps to
reproduce.

## Scope

The runtime, the `edgeslot` tool and agent, the SDKs, the plugins and
`install.sh` in this repository. What each part defends against, what is
out of scope and the audit results: [docs/SECURITY.md](docs/SECURITY.md).

## Supported versions

Nothing is released yet; fixes go to `main`. After the first release, the
newest one is supported.
