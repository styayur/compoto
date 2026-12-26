# Local investigation comparison · 2026-12-26

This is a document and implementation review. It has no comparative speed or detection measurements. The experiment is whether a single local snapshot plus a small reproducible observation can explain a decision without sending source to an account or turning an ambiguous match into an accepted risk.

| Reference | Useful property | Compoto test or constraint |
|---|---|---|
| [GitHub Advanced Security / Code Security](https://docs.github.com/en/code-security/reference/code-scanning/sarif-files/sarif-support) | SARIF partial fingerprints help correlate alerts on upload. | Hold producer identifiers constant across two conflicting symbols and refuse automatic triage transfer. |
| [Semgrep](https://docs.semgrep.dev/semgrep-code/remove-duplicates) | Duplicate suppression across analysis runs | Compare renamed files and duplicated blocks, retaining both occurrences and rejection reasons. |
| [CodeQL](https://codeql.github.com/docs/writing-codeql-queries/about-data-flow-analysis/) | Distinct local and global data flow | Navigate imported paths offline. Distinguish explicit flow steps from inferred reachability. Avoid database extraction cost when reviewing an existing report. |
| [SonarQube](https://docs.sonarsource.com/sonarqube-server/user-guide/issues/managing) | Issue review and lifecycle | Expose exactly which scan covered a previous issue. Test missing scanner versus a complete rescan. |
| [Joern](https://docs.joern.io/code-property-graph/) | Combines syntax, control and data dependencies | Import just the referenced slice. Measure graph expansion and retain unknown edges. |
| [DefectDojo](https://docs.defectdojo.com/triage_findings/finding_deduplication/) | Configurable deduplication and reimport | Retain rule version, bucket, matching method and evidence to replay a decision without a server. |
| [OSV-Scanner](https://google.github.io/osv-scanner/) | Package and vulnerability matching, offline mode | Track database age and distinguish a dependency match from deployed code reachability. |
| [Trivy](https://trivy.dev/docs/latest/guide/) | Several targets and scanner classes | Scope coverage by target and scanner. Compare native artifact size to paginated summaries. |
| [Gitleaks](https://github.com/gitleaks/gitleaks) | Purpose-specific secret scanning | Validate executable approval and redaction with synthetic canaries, never echo matched content to an agent. |
| [GUAC](https://docs.guac.sh/) | Links packages and attestations | Measure disk usage for one local provenance chain and support revocation without running a graph service. |
| [SARIF Viewer](https://github.com/microsoft/sarif-vscode-extension) | Editor navigation from a SARIF file | Measure time to the first bounded page, historical diff and trace review with no editor dependency. |

Use [CIB, CCB, CEB and CQB](RESEARCH_BACKLOG.md) with explicit coverage and refusal counts. The agent surface should return scoped, typed evidence with a bounded cursor. Comparisons against exported records must identify the tool version and any missing context. Never infer superiority from a product's documentation.
