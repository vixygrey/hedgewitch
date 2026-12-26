# Decision records

Each file records Hedgewitch's current decision on one topic, in the format Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) sets out.
The rules every repository on the estate follows are estate-wide and live in [Muniment's decision records](https://github.com/vixygrey/muniment/tree/main/docs/decisions); Hedgewitch keeps no copy.
Detailed rules live in specs in [docs/specs/](../specs/).
To add one, copy [_template.md](_template.md) to `<topic>.md`, then run `hedgewitch tend --index` to write its row in the table below, which Hedgewitch generates.

<!-- tend:topics -->

| Topic | Area | Scope | Status |
| :--- | :--- | :--- | :--- |
| [Audited profile checks](audited-profile-checks.md) | tend | repo | Accepted |
| [Cargo overgrowth](cargo-overgrowth.md) | overgrowth | repo | Accepted |
| [Dependencies](dependencies.md) | build | repo | Accepted |
| [Design document checks](design-document-checks.md) | tend | repo | Accepted |
| [Document placement](document-placement.md) | tend | repo | Accepted |
| [Draft checks](draft-checks.md) | tend | repo | Accepted |
| [The GitHub Action](github-action.md) | build | repo | Accepted |
| [Glossary checks](glossary-checks.md) | tend | repo | Accepted |
| [The grounds file](grounds-file.md) | configuration | repo | Accepted |
| [History line checks](history-line-checks.md) | tend | repo | Accepted |
| [JavaScript overgrowth](javascript-overgrowth.md) | overgrowth | repo | Accepted |
| [Merged branches](merged-branches.md) | prune | repo | Accepted |
| [Press](press.md) | press | repo | Accepted |
| [Prune](prune.md) | prune | repo | Accepted |
| [Reading repositories](reading-repositories.md) | reading | repo | Accepted |
| [Releases](releases.md) | build | repo | Accepted |
| [Shared files](shared-files.md) | walk | repo | Accepted |
| [Slow roots](slow-roots.md) | walk | repo | Accepted |
| [Spec checks](spec-checks.md) | tend | repo | Accepted |
| [Spec history](spec-history.md) | tend | repo | Accepted |
| [Stale flake inputs](stale-flake-inputs.md) | overgrowth | repo | Accepted |
| [Status checks](status-checks.md) | tend | repo | Accepted |
| [tend --migrate](tend-migrate.md) | tend | repo | Accepted |
| [tend](tend.md) | tend | repo | Accepted |
| [Threat model checks](threat-model-checks.md) | tend | repo | Accepted |
| [Touched tests](touched-tests.md) | tend | repo | Accepted |
| [Traceability matrix](traceability-matrix.md) | tend | repo | Accepted |
| [Test vector checks](vector-checks.md) | tend | repo | Accepted |
| [Walk document reports](walk-document-reports.md) | walk | repo | Accepted |
| [The walk report](walk-report.md) | walk | repo | Accepted |
| [Writing changes](writing-changes.md) | writing | repo | Accepted |

<!-- /tend:topics -->

## Former numbers

Hedgewitch's numbered records, and the topic each now lives in.
Each link in the first column is the record's last text.

| Former record | Topic |
| :--- | :--- |
| [ADR-0001](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0001-record-decisions.md) | Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) |
| [ADR-0002](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0002-dependencies-and-libraries.md) | [Dependencies](dependencies.md) |
| [ADR-0003](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0003-reading-the-estate.md) | [Reading repositories](reading-repositories.md) |
| [ADR-0004](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0004-writing-changes.md) | [Writing changes](writing-changes.md) |
| [ADR-0005](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0005-detecting-overgrowth.md) | [Cargo overgrowth](cargo-overgrowth.md) |
| [ADR-0006](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0006-json-report-schema.md) | [The walk report](walk-report.md) |
| [ADR-0007](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0007-grounds-file.md) | [The grounds file](grounds-file.md) |
| [ADR-0008](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0008-clone-cache.md) | [Reading repositories](reading-repositories.md) |
| [ADR-0009](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0009-what-walk-reports.md) | [The walk report](walk-report.md) |
| [ADR-0010](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0010-slow-roots.md) | [Slow roots](slow-roots.md) |
| [ADR-0011](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0011-overgrowth-scope.md) | [Cargo overgrowth](cargo-overgrowth.md) |
| [ADR-0012](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0012-prune-mechanics.md) | [Prune](prune.md) |
| [ADR-0013](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0013-press-mechanics.md) | [Press](press.md) |
| [ADR-0014](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0014-stale-flake-inputs.md) | [Stale flake inputs](stale-flake-inputs.md) |
| [ADR-0015](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0015-javascript-overgrowth.md) | [JavaScript overgrowth](javascript-overgrowth.md) |
| [ADR-0016](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0016-walk-build.md) | [Cargo overgrowth](cargo-overgrowth.md) |
| [ADR-0017](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0017-git-alone.md) | [Writing changes](writing-changes.md) |
| [ADR-0018](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0018-tend-decision-records.md) | [tend](tend.md) |
| [ADR-0019](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0019-tend-migrate.md) | [tend --migrate](tend-migrate.md) |
| [ADR-0020](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0020-tend-decision-paragraph.md) | [tend](tend.md) |
