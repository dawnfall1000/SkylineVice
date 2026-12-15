## Dispatcher comparison on live3o

Set `$env:SV_DISPATCH_TSV="target/dispatch-sites.tsv"` before the [AnyKyty comparison](../../../../tools/anykyty/README.md#compare-the-city-trace-to-a-staged-renderer). Then run

```powershell
py -3.12 -B tools/anykyty/job_omissions.py target/ps5-kyty-live3o.log.err target/dispatch-join.tsv > target/dispatch-skipped.tsv
```

The staged SHA256 is `7247e122d8cc379bf8d094272c7dbf3f2e19f15805285301e60b21508e89e570`. All 880 original edges across 155 executing entries survived. Only 139 had site samples. Native stderr reports skipped jobs with seven direct entry matches (types 11, 13, 18, 19, 36, 65 and 82) plus ten producer links. Type 65 at 02E33470 has 2,847 AnyKyty instruction samples. Distinguish this skipped job from other geometry paths called job 65.

| Caller | Registered | Refused | Omitted | Untouched | Group only | Unlisted |
|---|---:|---:|---:|---:|---:|---:|
| Main view 0369E590 | 7 | 0 | 84 | 1 | 184 | 225 |
| Post 03837D00 | 11 | 31 | 154 | 0 | 0 | 257 |

These are static routes when selected. The census expands repeats by decoding original ELF calls, then checks site and target. Registration includes CPU work. Refusal includes selected arms that lack required resources. No counts imply actual selection, submission or completion. Recheck the live3o group list in mv_dispatch.py and the reviewed refusal and omission tables in post_sites.py after owner changes.

The remaining group matches need per-operation review, especially MV-16 (56), MV-08 (53) and MV-09 (42). Among unlisted calls, canonical Zword lookup identifies 212 calls to ReplaceLegacyTextureSlotRefAndRelease (0092E0D0, stale inventory name sub_92E0D0) and 102 to RolloverRendererCommandContext (011F7180). Check native resource retention and deferred work before crediting either. Both already have canonical comments. PE isolation remains 2,796/5,116.
