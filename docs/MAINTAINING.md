# Maintaining Glimvo

## Triage

Start with the workflow. Ask for the Windows build, Glimvo version and the shortest reproducible example. Request only the display layout, scaling, shortcut state or performance sample needed to decide. Keep real captures, personal paths and configuration files private. Route sensitive reports through [SECURITY.md](../SECURITY.md).

- **Fix first** when a change risks lost work, accidental disclosure, corrupt output, crashes or broken capture. Pause a release when any of these is reproducible.
- **Refine** a useful idea by asking for one focused change, a smaller dependency-free implementation or evidence from the target hardware. Give the author a measurable acceptance condition.
- **Hold** a good proposal when its cost or interaction with another feature is unclear. Label it `hold`, record the open question and say what would reopen the decision. Revisit holds at milestone planning.
- **Close** duplicates with a link. For ideas outside scope, explain the specific constraint and leave room for new evidence.

## Required review for every pull request

Read the full diff against the merge base before running contributor code. Include hidden files, generated resources, lockfiles, binary changes, build scripts and workflows. Repeat the review after new commits. A green CI run alone is insufficient.

1. Trace inputs, outputs and privileges. Check for hidden entry points or backdoors, obfuscated code, unexpected process execution, network calls, update checks, silent telemetry and changes to clipboard, file, temporary storage or registry access.
2. Account for every dependency and feature change. Inspect transitive additions, sources, checksums, `build.rs`, proc macros, CI action pins, permissions, artifact contents and any access to credentials. Require reproducible sources for replacement binaries.
3. Review every unsafe boundary for ABI and pointer validity, ownership, lifetime, callback and thread rules, lengths and overflow. Check GDI selection and cleanup, cancellation, partial writes, resource limits and error paths. Verify redacted exports with synthetic pixels.
4. Block merging while behavior is unexplained. Request a focused revision or use private reporting for sensitive findings. Run reviewed changes in a clean Windows environment without personal files or secrets. Never use a privileged workflow to execute untrusted PR code.
5. Run the [contributor checks](../CONTRIBUTING.md) on the final revision. Compare release size, startup, idle CPU and memory and relevant active workflows on like hardware. Aim for roughly 8 MiB idle, no idle timers and a sub-1 MiB binary. Check English, Arabic, shortcuts, keyboard cancellation and affected DPI layouts. Record the result and remaining limits in the review.

## Reply as uqruu8

Write a short, direct answer in your own words. Name the useful outcome, the concrete trade-off and the next step. Avoid stock praise, canned responses, decorative punctuation and emoji strings.

> I like being able to repeat a capture. Can we reuse the last rectangle in memory? That would keep the shortcut fast and avoid saving screen coordinates to disk.

> I'll put this on hold until we have a recording sample on an older laptop. A CPU reading and the output size for the same 30-second clip would help.

## Merge and release

Merge small, reviewed changes once the checks pass. Keep each user-visible change under **Unreleased** in [CHANGELOG.md](../CHANGELOG.md). A merge does not trigger a release. Group compatible features into a minor milestone and ship focused fixes as patches. For a breaking change or the first stable release, follow the major-version rule in [VERSIONING.md](VERSIONING.md).

Before release, verify the final version, dated notes, PE metadata, package hash and smoke tests. Include the license and current guides. Exclude personal settings, captures and test fixtures. Keep tagging, publishing and any external announcement subject to explicit approval.
