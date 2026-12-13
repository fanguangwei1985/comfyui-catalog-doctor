# Security Policy

## Reporting a vulnerability

Please do not open a public issue containing an exploitable vulnerability or private endpoint details. Contact the maintainers privately through the GitHub repository's security reporting feature once the repository is published.

## Data handling

- Existing directories are inspected read-only.
- The `probe` command contacts only the URL explicitly supplied by the user.
- No telemetry or automatic report upload exists.
- Probe responses are capped at 256 MiB.
- Reports redact endpoint hosts and absolute paths by default.
- Review reports before sharing: node names and input-choice counts can still reveal details about an installation.

## Synthetic directory cleanup

The cleanup command requires both an exact ownership marker and the explicit `--confirm` flag. Do not weaken these checks.
