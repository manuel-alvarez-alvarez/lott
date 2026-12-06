# ci-checkout Specification

## Purpose

CI checkout prepares the repository before the checks run.

## Requirements

### Requirement: Compatible checkout object format
The CI checkout SHALL initialize Git with SHA-256 on Linux and macOS.

#### Scenario: Fetch SHA-256 history
- **WHEN** checkout initializes a repository and fetches the SHA-256 remote
- **THEN** the fetch succeeds and preserves the commit ID
