# Changelog — `armature-events`

All notable changes to this crate will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Earlier changes are recorded in the workspace [`CHANGELOG.md`](../CHANGELOG.md).

## [Unreleased]

## [0.4.0] - 2026-12-04

### Changed

- **Breaking:** replaced `chrono` with `time` 0.3 (`chrono` is unmaintained, RUSTSEC-2026-0543). Public API changes:
  - `Event::timestamp(&self) -> chrono::DateTime<Utc>` → `Event::timestamp(&self) -> time::OffsetDateTime` (every `Event` implementation must change its signature).
  - `EventMetadata::timestamp: chrono::DateTime<Utc>` → `time::OffsetDateTime` (always UTC; `EventMetadata::new` uses `OffsetDateTime::now_utc()`). This also affects `DomainEvent`, which flattens `EventMetadata`.

  The serde wire format is unchanged: `timestamp` is still written byte-for-byte as chrono wrote it (RFC 3339 in UTC with a `Z` suffix and a 0/3/6/9-digit fraction, e.g. `"2026-01-02T03:04:05.120Z"`), any RFC 3339 value is accepted on input and normalized to UTC, and JSON written by the chrono-based versions still deserializes. To migrate, add `time = "0.3"` to your `Cargo.toml`, replace `chrono::DateTime<Utc>` with `time::OffsetDateTime` and `Utc::now()` with `OffsetDateTime::now_utc()`.
- Raised the MSRV to Rust 1.100 (`rust-version = "1.100"`); the CI MSRV job now checks on 1.100.0.

## [0.3.3] - 2026-10-29

### Changed

- CI: actions pinned to commit SHAs, a least-privilege `GITHUB_TOKEN`, and Dependabot for actions.

## [0.3.2] - 2026-09-15

### Changed

- Dependencies bumped to their latest releases: `tokio` 1.52 → 1.53, `uuid` 1.23 → 1.26.

## [0.3.1] - 2026-08-04

### Fixed

- Requirements on sibling armature crates name a minor instead of `0`. Under
  Cargo's 0.x rules `version = "0"` matches any release ever made, and edition
  2024 selects the MSRV-aware resolver, so a consumer declaring an older
  `rust-version` was handed the oldest version satisfying it — resolving
  `armature-core = "0"` on Rust 1.89 produced `armature-core 0.2.3` while an
  explicit `armature-core = "0.8"` elsewhere in the same graph pulled 0.8.2.
  Two copies of core, and a build failing on symbols the older one lacks. Each
  0.x minor in this family is a breaking change, so the requirement now names
  one. No API change.
