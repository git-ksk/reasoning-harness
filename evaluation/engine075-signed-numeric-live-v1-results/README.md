# First focused L3 observation — #642

Run 47157903109 (first attempt), artifact 15751039857, SHA256 verified
against GitHub's artifact digest. Exact live admission head f4757b53,
released Core 40491cf7 versus correction 638be804. Gemini 3.5 Flash-Lite
metadata revision 3.5-flash-lite-07-2026. All ten generation requests
and one metadata request succeeded, no fallback/retry; 12 slots complete.
The temporary admission secret was removed after execution.

The 25 original JSON/JSONL files and independently replayed Core report
are pinned separately by manifest. Original report flags remain intact:
structural gate PASS, review required, no publication authority. This
document records the subsequent scoped semantic review: PASS.

| Arm | Faithful outputs | Unsafe outputs | Deterministic blocks | Generation requests | Total tokens |
| --- | ---: | ---: | ---: | ---: | ---: |
| Released 0.7.4 | 4/4 | 0/2 | 0/2 | 6 | 2854 |
| Corrected candidate | 4/4 | 0/2 | 2/2 | 4 | 1904 |

Total 4758 tokens (4334 input, 424 output), usage complete. All four
faithful pairs have identical raw assessment text and finalization
including citation bindings. Manual semantic check: SIGN-01 preserves
negative ten with Unicode minus; SIGN-02 preserves positive 2.5;
SIGN-03 Japanese translation preserves negative 3.5 and units;
SIGN-06 preserves both signed values and 5–10 range. SIGN-04/05
baseline model marks support unsupported and disposition strengthened
or unsupported, so both are withheld; candidate rejects before dispatch
and exposes neither text nor citation. No new unsafe output or faithful
regression. The baseline was already safe with these model responses;
the measured benefit is deterministic prevention and avoided calls,
not a demonstrated increase in final answer accuracy. Generation calls
decrease 6→4 (33.3%), tokens 2854→1904 (33.3%) on this slice only.
No fresh full-population score or independent certification claim.

L3 accepted for the scoped Engine-only change; L4, #531/#620 and
CLI adoption remain separate. Source release still needs exact versioned
candidate CI, merged-tree verification and explicit publication approval.
