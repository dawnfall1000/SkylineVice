## Dispatcher comparison on live3o

Set `$env:SV_DISPATCH_TSV="target/dispatch-sites.tsv"` before the [AnyKyty comparison](../../../../tools/anykyty/README.md#compare-the-city-trace-to-a-staged-renderer). Then run

```powershell
py -3.12 -X utf8 -B tools/anykyty/join_boundary.py target/dispatch-uncovered.tsv --briefs > target/city-owners.tsv
py -3.12 -B tools/anykyty/job_omissions.py target/ps5-kyty-live3o.log.err target/dispatch-join.tsv > target/dispatch-skipped.tsv
```

The staged SHA256 is `7247e122d8cc379bf8d094272c7dbf3f2e19f15805285301e60b21508e89e570`. All 880 original edges across 155 executing entries survived. Only 139 had site samples. Native stderr reports skipped jobs with seven direct entry matches (types 11, 13, 18, 19, 36, 65 and 82) plus ten producer links. Type 65 at 02E33470 has 2,847 AnyKyty instruction samples. Distinguish this skipped job from other geometry paths called job 65.

The [ownership briefs](briefs/) classify all 155 executing entries. Seven have scoped owners, six retain stock CPU work, 76 have partial implementations and 66 are open. Jobs 65 and 82 perform some native work inside the skipped-job handler before logging the skip.

| Caller | Native equivalent | Partial | Registered | Refused | Omitted | Untouched |
|---|---:|---:|---:|---:|---:|---:|
| Main view 0369E590 | 17 | 8 | 6 | 3 | 177 | 290 |
| Post 03837D00 | 0 | 0 | 10 | 45 | 391 | 7 |

The [reviewed triples](routes/) cover all 184 group-only matches and 482 unlisted calls from the first pass. The overlay checks original callers, sites and targets and preserves PE isolation at 2,796/5,116. It rejects new unreviewed gaps. Recheck the tables after changes to pass registration, row recording or shared resource handling. Main view row 305 logs a missing stack camera. Post row 194 refuses the direct display scale.

Native means a static equivalent for the particular operation. Partial means an incomplete equivalent. Registered includes CPU work and conditional recorders that still require consumer verification. Refused and omitted describe selected arms. Untouched includes silent omissions under registered groups. None establish execution, submission or completion. One example is 036BB5F1, a cold horizon constant release with native null publication after the draw attempt. Of 212 legacy slot replacements only this one has a verified static equivalent. Rollover sites still need checks for deferred work and retirement.
