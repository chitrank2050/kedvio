# Kedvio documentation sources

Start with the [CLI documentation](content/index.md).

[PLAN.md](../PLAN.md) is the sole active CLI release contract. The [maintainer runbook](release/maintainer-runbook.md) defines release mechanics; the existing [release record](evaluations/cli-gap-closure/acceptance.md) records execution. Historical plans and receipts preserve evidence and supply no additional release gates.

## Layout

- `content/`: maintained user documentation and the only intended input for the future documentation site.
- `plans/`: historical implementation/design records; PLAN.md is the only active release plan.
- `evaluations/`: dated evidence and receipts with their original provenance.
- `release/` and `development/`: maintainer procedures.
- `archive/`: historical plans.

The old user-guide paths contain forwarding links so existing plans and receipts remain usable. Their content is maintained only under `content/`. Engineering and app material stays outside the site content directory. Monoline adoption and site deployment are separate work; neither is installed here.

Closed research tooling is preserved at Git revision `6e165d0`; see the [development guide](development/local-cargo.md#check-the-product) for reproduction. Keep its results historical and retain fixtures used by current product tests. The [release runbook](release/maintainer-runbook.md) and `scripts/dev-local.sh check` are the maintained procedure and offline check entrypoint.
