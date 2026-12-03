<!-- Title: type(scope): description   (types: feat, fix, refactor, docs, test, chore) -->

## Summary

<!-- What changes and why, in a few sentences. -->

## Issue

<!-- Replace this comment with: Closes #N   (or Refs #N if the issue stays open) -->

## Requirements

<!--
List the requirements this implements or changes, for example REQ-CORE-001.
If none applies, replace this comment with one line: No requirement: <reason>
-->

## Scope

<!-- What is deliberately not in this pull request. -->

## Verification

<!-- What you ran and what it showed. Name the tests that cover each acceptance criterion. -->

## Author checklist

- [ ] `cargo fmt --all -- --check` is clean
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` is clean
- [ ] `cargo test --workspace --all-features` passes
- [ ] Tests that verify an acceptance criterion name the requirement identifier
- [ ] The requirement's status is updated (`Implemented` or `Verified`)
- [ ] User documentation that this change makes wrong is updated
- [ ] Nothing outside the stated scope is changed

## Reviewer checklist

- [ ] Each acceptance criterion of the listed requirements is met, and a test shows it
- [ ] New tests would fail without the change
- [ ] Public API changes and new dependencies have an accepted decision record
- [ ] `unsafe` code has a `SAFETY` comment and explicit approval
- [ ] Every review comment is resolved
