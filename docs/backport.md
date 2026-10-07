# Backport ledger (ADR 0035)

The game runs on the GPU path. The public CPU sandbox gets features as backports, chosen one by one. One row a
feature. "Backport" says what a port would take, and the feature's ADR has the detail in its "CPU backport"
section.

| feature | GPU | CPU | backport |
|---|---|---|---|
| water, one density | yes (ADR 0032) | yes | (origin CPU) |
| ground drawn and erased, water placed | yes (ADR 0034 step 1) | yes | (origin CPU): the edits are `Command::Fill`/`Erase`, which the GPU takes the result of |
| sand, gravel, soil, snow | no | yes | (origin CPU) |
| brine, oil, crude, lava | no | yes | (origin CPU) |
| rigid bodies | no | yes | (origin CPU) |
| adapter check, one tick a frame when behind | yes (ADR 0035) | n/a | the one-tick rule is viewer code: cheap if the CPU path wants it |
| fewer dispatches a substep | roadmap (STATE) | n/a | GPU only by nature |
