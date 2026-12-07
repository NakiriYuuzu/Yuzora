---- MODULE TrustList ----
\* yuzora_core::git_trust::trust_at (add_to_list + replace): writers in
\* several processes add folder ids to trusted.json. Each takes its process's
\* mutex (HERE), then the lock file's lock (when the file system has locks),
\* reads the list, writes <file>.<pid>.tmp and renames it over the list.
\* NoLostTrust: an id whose trust_at returned stays in the list.
\* TmpAlone: no two writers fill the same temp file at once.
EXTENDS Naturals, FiniteSets

CONSTANTS Procs, Threads, LocksWork

Writers == Procs \X Threads
None == <<"none", "none">>

VARIABLES file, here, flock, tmp, pc, seen

vars == <<file, here, flock, tmp, pc, seen>>

Init ==
    /\ file = {}
    /\ here = [p \in Procs |-> None]
    /\ flock = None
    /\ tmp = [p \in Procs |-> {}]
    /\ pc = [w \in Writers |-> "here"]
    /\ seen = [w \in Writers |-> {}]

LockHere(w) ==
    /\ pc[w] = "here" /\ here[w[1]] = None
    /\ here' = [here EXCEPT ![w[1]] = w]
    /\ pc' = [pc EXCEPT ![w] = "flock"]
    /\ UNCHANGED <<file, flock, tmp, seen>>

\* A file system without locks: File::lock answers Unsupported and the write goes on.
LockFile(w) ==
    /\ pc[w] = "flock"
    /\ IF LocksWork THEN flock = None /\ flock' = w ELSE flock' = flock
    /\ pc' = [pc EXCEPT ![w] = "read"]
    /\ UNCHANGED <<file, here, tmp, seen>>

Read(w) ==
    /\ pc[w] = "read"
    /\ seen' = [seen EXCEPT ![w] = file]
    /\ pc' = [pc EXCEPT ![w] = "tmp"]
    /\ UNCHANGED <<file, here, flock, tmp>>

WriteTmp(w) ==
    /\ pc[w] = "tmp"
    /\ tmp' = [tmp EXCEPT ![w[1]] = seen[w] \cup {w}]
    /\ pc' = [pc EXCEPT ![w] = "rename"]
    /\ UNCHANGED <<file, here, flock, seen>>

Rename(w) ==
    /\ pc[w] = "rename"
    /\ file' = tmp[w[1]]
    /\ tmp' = [tmp EXCEPT ![w[1]] = {}]
    /\ pc' = [pc EXCEPT ![w] = "unlock"]
    /\ UNCHANGED <<here, flock, seen>>

Unlock(w) ==
    /\ pc[w] = "unlock"
    /\ flock' = IF flock = w THEN None ELSE flock
    /\ here' = [here EXCEPT ![w[1]] = None]
    /\ pc' = [pc EXCEPT ![w] = "done"]
    /\ UNCHANGED <<file, tmp, seen>>

Next == \E w \in Writers : LockHere(w) \/ LockFile(w) \/ Read(w) \/ WriteTmp(w) \/ Rename(w) \/ Unlock(w)

Spec == Init /\ [][Next]_vars

NoLostTrust == \A w \in Writers : pc[w] = "done" => w \in file
TmpAlone == \A p \in Procs : Cardinality({w \in Writers : w[1] = p /\ pc[w] \in {"rename"}}) <= 1
====
