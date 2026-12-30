# Security policy

## Supported versions

Security fixes are applied to the latest version on the default branch. Releases before the latest release may not receive backports.

## Reporting a vulnerability

Please report security issues privately through GitHub's **Report a vulnerability** feature if it is enabled for this repository. Do not publish exploit details, private activity data, database files, browser history, credentials or tokens in a public issue.

Include the affected version, the impact and the smallest safe reproduction you can provide. Redact personal paths, URLs, window titles and hostnames. Maintainers will acknowledge reports and coordinate a fix and disclosure.

## Privacy and threat boundaries

NebulaTrack keeps collected activity in a local SQLite database by default. Optional calendar feeds and hosted AI providers can send requests outside the device when a user connects or chooses them. The app's local API uses loopback or a user-local Unix socket. These properties reduce exposure but do not replace operating-system account security. Private-window detection is best effort and depends on sensor metadata.
