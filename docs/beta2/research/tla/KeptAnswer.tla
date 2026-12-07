---- MODULE KeptAnswer ----
\* yuzora_core::git_trust::programs_here_at, kept_answer, still_stands and
\* index_is_plain. A scan's answer is kept with the stamps of the files it
\* came from; a later call returns it while the stamps are the same, or while
\* only the index changed and still reads as plain. A writer changes the
\* repository's config, its index (plain, or with a gitlink) and a
\* submodule's config meanwhile; every write gives that file a new stamp (the
\* kernel's change time: file systems without one, and files changed within
\* RACY of the scan, are never kept, so the abstraction holds). Each look at a
\* file is its own step, in the code's order (index, then config). Whether a
\* new stamp is old enough to keep (RACY) is a free choice here.
\* Abstracted away: HEAD, objects/, refs/, remotes/, branches/, modules/ and
\* the .git lookup (all compared exactly like the config's stamp).
\*
\* EntryConsistent: a kept answer is the answer of the files whose stamps it holds.
\* LikeAScan: every answer is one a scan running alongside the call could have
\* given: the answer of the config at some moment of the call, the index at
\* that moment or later, and the submodule's config later still (git reads
\* them in that order and at no one instant).
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Callers, MaxWrites, MaxCalls

CfgVals == {"clean", "evil"}
IdxVals == {"plain1", "plain2", "gitlink"}
Answer(c, i, s) == IF c = "evil" \/ (i = "gitlink" /\ s = "evil") THEN "unsafe" ELSE "safe"
NoEntry == [c |-> 99, i |-> 99, keys |-> "none"]
Stamps == 0..MaxWrites

VARIABLES cfg, idx, sub, cfgStamp, idxStamp, cfgAt, idxAt, writes, entry, pc, calls, l, result, seenC, seenCI, could

vars == <<cfg, idx, sub, cfgStamp, idxStamp, cfgAt, idxAt, writes, entry, pc, calls, l, result, seenC, seenCI, could>>

Blank == [e |-> NoEntry, same |-> FALSE, s1 |-> 0, ic |-> "plain1", bc |-> 0, bi |-> 0, rc |-> "clean", ri |-> "plain1", rs |-> "clean", ok |-> TRUE]

Init ==
    /\ cfg \in CfgVals /\ idx \in IdxVals /\ sub \in CfgVals
    /\ cfgStamp = 0 /\ idxStamp = 0
    /\ cfgAt = [n \in Stamps |-> cfg] /\ idxAt = [n \in Stamps |-> idx]
    /\ writes = 0
    /\ entry = NoEntry
    /\ pc = [p \in Callers |-> "idle"]
    /\ calls = [p \in Callers |-> 0]
    /\ l = [p \in Callers |-> Blank]
    /\ result = [p \in Callers |-> "none"]
    /\ seenC = [p \in Callers |-> {}]
    /\ seenCI = [p \in Callers |-> {}]
    /\ could = [p \in Callers |-> {}]

\* What a scan alongside each running call could have read, once the files are c, i, s.
Seen(c, i, s) ==
    LET C(p) == seenC[p] \cup {c}
        CI(p) == seenCI[p] \cup (C(p) \X {i})
    IN /\ seenC' = [p \in Callers |-> IF pc[p] = "idle" THEN seenC[p] ELSE C(p)]
       /\ seenCI' = [p \in Callers |-> IF pc[p] = "idle" THEN seenCI[p] ELSE CI(p)]
       /\ could' = [p \in Callers |-> IF pc[p] = "idle" THEN could[p] ELSE could[p] \cup {Answer(x[1], x[2], s) : x \in CI(p)}]

\* ---- the writer ----
WriteCfg(v) ==
    /\ writes < MaxWrites
    /\ cfg' = v /\ cfgStamp' = cfgStamp + 1 /\ cfgAt' = [cfgAt EXCEPT ![cfgStamp + 1] = v]
    /\ writes' = writes + 1
    /\ Seen(v, idx, sub)
    /\ UNCHANGED <<idx, sub, idxStamp, idxAt, entry, pc, calls, l, result>>

WriteIdx(v) ==
    /\ writes < MaxWrites
    /\ idx' = v /\ idxStamp' = idxStamp + 1 /\ idxAt' = [idxAt EXCEPT ![idxStamp + 1] = v]
    /\ writes' = writes + 1
    /\ Seen(cfg, v, sub)
    /\ UNCHANGED <<cfg, sub, cfgStamp, cfgAt, entry, pc, calls, l, result>>

\* A submodule's config has no stamp in the entry: only a gitlink leads the scan there.
WriteSub(v) ==
    /\ writes < MaxWrites
    /\ sub' = v /\ writes' = writes + 1
    /\ Seen(cfg, idx, v)
    /\ UNCHANGED <<cfg, idx, cfgStamp, idxStamp, cfgAt, idxAt, entry, pc, calls, l, result>>

Writer == \/ \E v \in CfgVals : WriteCfg(v)
          \/ \E v \in IdxVals : WriteIdx(v)
          \/ \E v \in CfgVals : WriteSub(v)

\* ---- a caller ----
Go(p, at) == pc' = [pc EXCEPT ![p] = at]
Set(p, f) == l' = [l EXCEPT ![p] = f]
Files == <<cfg, idx, sub, cfgStamp, idxStamp, cfgAt, idxAt, writes>>
Quiet == UNCHANGED <<seenC, seenCI, could>>

\* kept_answer: the entry, cloned under the lock.
Start(p) ==
    /\ pc[p] = "idle" /\ calls[p] < MaxCalls
    /\ calls' = [calls EXCEPT ![p] = @ + 1]
    /\ Set(p, [Blank EXCEPT !.e = entry])
    /\ Go(p, IF entry = NoEntry THEN "bi" ELSE "lookIdx")
    /\ seenC' = [seenC EXCEPT ![p] = {cfg}]
    /\ seenCI' = [seenCI EXCEPT ![p] = {<<cfg, idx>>}]
    /\ could' = [could EXCEPT ![p] = {Answer(cfg, idx, sub)}]
    /\ UNCHANGED Files /\ UNCHANGED <<entry, result>>

\* still_stands: the stamps in stamps_of's order, the index before the config.
LookIdx(p) ==
    /\ pc[p] = "lookIdx"
    /\ Set(p, [l[p] EXCEPT !.same = (idxStamp = l[p].e.i)])
    /\ Go(p, "lookCfg")
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<entry, calls, result>>

\* Any other file changed: dropped (whatever is kept now), and scanned for.
LookCfg(p) ==
    /\ pc[p] = "lookCfg"
    /\ IF cfgStamp # l[p].e.c
         THEN entry' = NoEntry /\ Go(p, "bi") /\ UNCHANGED result
       ELSE IF l[p].same
         THEN result' = [result EXCEPT ![p] = l[p].e.keys] /\ Go(p, "ret") /\ UNCHANGED entry
       ELSE Go(p, "ip1") /\ UNCHANGED <<entry, result>>
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<calls, l>>

\* index_is_plain: its stamp, its bytes, its stamp again.
Ip1(p) ==
    /\ pc[p] = "ip1" /\ Set(p, [l[p] EXCEPT !.s1 = idxStamp]) /\ Go(p, "ip2")
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<entry, calls, result>>
Ip2(p) ==
    /\ pc[p] = "ip2" /\ Set(p, [l[p] EXCEPT !.ic = idx]) /\ Go(p, "ip3")
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<entry, calls, result>>
Ip3(p) ==
    /\ pc[p] = "ip3"
    /\ IF idxStamp = l[p].s1 /\ l[p].ic # "gitlink"
         THEN /\ result' = [result EXCEPT ![p] = l[p].e.keys]
              \* The new stamp is kept or not (RACY); only over the entry looked at.
              /\ \/ entry' = entry
                 \/ entry' = IF entry = l[p].e THEN [entry EXCEPT !.i = l[p].s1] ELSE entry
              /\ Go(p, "ret")
         ELSE entry' = NoEntry /\ Go(p, "bi") /\ UNCHANGED result
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<calls, l>>

\* programs_here_at: stamps before, the scan's reads, stamps after, then kept or not.
Step(p, from, to, f) ==
    /\ pc[p] = from /\ Set(p, f) /\ Go(p, to)
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<entry, calls, result>>

Store(p) ==
    /\ pc[p] = "ac"
    /\ LET ans == Answer(l[p].rc, l[p].ri, l[p].rs)
           same == l[p].ok /\ cfgStamp = l[p].bc
       IN /\ result' = [result EXCEPT ![p] = ans]
          /\ \/ entry' = entry
             \/ /\ l[p].ri # "gitlink" /\ same
                /\ entry' = [c |-> l[p].bc, i |-> l[p].bi, keys |-> ans]
    /\ Go(p, "ret")
    /\ UNCHANGED Files /\ Quiet /\ UNCHANGED <<calls, l>>

\* What a call held ends with it (fewer states; nothing reads it after).
Return(p) ==
    /\ pc[p] = "ret" /\ Go(p, "idle")
    /\ Set(p, Blank)
    /\ result' = [result EXCEPT ![p] = "none"]
    /\ seenC' = [seenC EXCEPT ![p] = {}]
    /\ seenCI' = [seenCI EXCEPT ![p] = {}]
    /\ could' = [could EXCEPT ![p] = {}]
    /\ UNCHANGED Files /\ UNCHANGED <<entry, calls>>

Caller(p) ==
    \/ Start(p) \/ LookIdx(p) \/ LookCfg(p) \/ Ip1(p) \/ Ip2(p) \/ Ip3(p)
    \/ Step(p, "bi", "bc", [l[p] EXCEPT !.bi = idxStamp])
    \/ Step(p, "bc", "rc", [l[p] EXCEPT !.bc = cfgStamp])
    \/ Step(p, "rc", "ri", [l[p] EXCEPT !.rc = cfg])
    \/ Step(p, "ri", "rs", [l[p] EXCEPT !.ri = idx])
    \/ Step(p, "rs", "ai", [l[p] EXCEPT !.rs = sub])
    \/ Step(p, "ai", "ac", [l[p] EXCEPT !.ok = (idxStamp = l[p].bi)])
    \/ Store(p) \/ Return(p)

Next == Writer \/ \E p \in Callers : Caller(p)

Spec == Init /\ [][Next]_vars

\* The callers are alike.
Perms == Permutations(Callers)

TypeOK == entry = NoEntry \/ (entry.c \in Stamps /\ entry.i \in Stamps)
EntryConsistent ==
    entry # NoEntry => (idxAt[entry.i] # "gitlink" /\ entry.keys = Answer(cfgAt[entry.c], idxAt[entry.i], "clean"))
LikeAScan == \A p \in Callers : pc[p] = "ret" => result[p] \in could[p]
====
