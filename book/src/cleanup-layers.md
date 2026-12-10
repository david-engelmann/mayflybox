# Three-Layer Teardown and Orphan Cleanup

Mayflybox destroys single-run state deterministically across normal exit, interrupts, supervisor `SIGKILL`, and crashed parents (`MF-12`).

## Layered recovery responsibilities

1. Supervisor exit or interrupt (`SIGTERM`, `SIGINT`, or normal task finish) tears down the entire `run-<id>` directory tree immediately and records `sandbox_removed`.
2. Detached `janitor` subcommand watches the supervisor pipe and removes the sandbox if the supervisor disappears without writing a token-authenticated clean marker via `O_NOFOLLOW` regular-file creation.
3. Next-run orphan sweep under `--root` scans expired `run-<id>` directories past the `5.0` second grace window whose bounded regular `.mayfly-provenance` file matches `run-<id>` and whose canonical path appears in zero live `/proc/<pid>/cmdline` entries.

## Remaining edge limit

If both supervisor and janitor die before `.mayfly-provenance` lands on disk, an empty `run-<id>` skeleton directory can remain until removed manually, as documented honestly in `CONTRACT.md` `MF-12`.
