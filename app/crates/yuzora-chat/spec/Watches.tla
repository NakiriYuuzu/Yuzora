---------------------------- MODULE Watches ----------------------------
(***************************************************************************)
(* Who follows a terminal in hub.rs, and what that holds: Hub.sessions (map),*)
(* a session's views (subs), the transcript folder it watches (watching,     *)
(* counted in Hub.watched as ref), and the lines a view gets (q). Each step  *)
(* is one critical section, or one step outside a lock.                      *)
(*                                                                          *)
(*   A watches the terminal, then leaves;  B watches it and stays.          *)
(*   b1, b2 bind it (rebind_later, a status, a sent message): each may move *)
(*     it to another transcript and watch that one's folder.                 *)
(*   T is a screen reader's retry_watch, on the session it was started for. *)
(*   E sends entries (pump) to the views.                                    *)
(*   A view (main.js) drops events until its snapshot, then applies them.   *)
(*                                                                          *)
(* FIXED = FALSE is the code before this change, FIXED = TRUE after it.     *)
(*                                                                          *)
(* Run:  tlc -workers 8 -deadlock -config Watches.cfg Watches.tla          *)
(*       tlc -workers 8 -deadlock -config WatchesBefore.cfg Watches.tla    *)
(***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS FIXED, NONE

Clients == {"A", "B"}
Binders == {"b1", "b2"}
Paths == {"p1", "p2"}
MaxSess == 3
NoView == -1
Broken == -2

VARIABLES map, made, subs, closed, path, watching, ref, version, q, view,
          cpc, cs, utook, snapv, bpc, bs, bnp, btook, busy, tpc, ts, tp, sends

vars == <<map, made, subs, closed, path, watching, ref, version, q, view,
          cpc, cs, utook, snapv, bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

Sess == 1..MaxSess

Init == /\ map = 0 /\ made = 0
        /\ subs = [s \in Sess |-> {}] /\ closed = [s \in Sess |-> FALSE]
        /\ path = [s \in Sess |-> NONE] /\ watching = [s \in Sess |-> NONE]
        /\ ref = [p \in Paths |-> 0] /\ version = [s \in Sess |-> 0]
        /\ q = [c \in Clients |-> <<>>] /\ view = [c \in Clients |-> NoView]
        /\ cpc = [c \in Clients |-> "get"] /\ cs = [c \in Clients |-> 0]
        /\ utook = NONE /\ snapv = [c \in Clients |-> 0]
        /\ bpc = [b \in Binders |-> "start"] /\ bs = [b \in Binders |-> 0]
        /\ bnp = [b \in Binders |-> NONE] /\ btook = [b \in Binders |-> NONE]
        /\ busy = [s \in Sess |-> FALSE]
        /\ tpc = "start" /\ ts = 0 /\ tp = NONE /\ sends = 2

Send(subscribers, msg) == [c \in Clients |-> IF c \in subscribers THEN Append(q[c], msg) ELSE q[c]]

(* ---- a view: watch (session(), then push and snapshot under the lock), unwatch ---- *)

(* session(): the map's session, or a new one. After the change a closed one is replaced. *)
Get(c) == /\ cpc[c] = "get"
          /\ IF map # 0 /\ ~(FIXED /\ closed[map])
             THEN /\ cs' = [cs EXCEPT ![c] = map] /\ UNCHANGED <<map, made>>
             ELSE /\ made < MaxSess /\ made' = made + 1 /\ map' = made + 1
                  /\ cs' = [cs EXCEPT ![c] = made + 1]
          /\ cpc' = [cpc EXCEPT ![c] = "push"]
          /\ UNCHANGED <<subs, closed, path, watching, ref, version, q, view, utook, snapv,
                         bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

(* Before the change the snapshot was taken here and sent after the lock; after it,  *)
(* a closed session sends the view back to session(), and the answer goes out here. *)
Push(c) == /\ cpc[c] = "push"
           /\ IF FIXED /\ closed[cs[c]]
              THEN /\ cpc' = [cpc EXCEPT ![c] = "get"] /\ UNCHANGED <<subs, q, snapv>>
              ELSE /\ subs' = [subs EXCEPT ![cs[c]] = @ \cup {c}]
                   /\ snapv' = [snapv EXCEPT ![c] = version[cs[c]]]
                   /\ IF FIXED
                      THEN /\ q' = [q EXCEPT ![c] = Append(@, <<"snap", version[cs[c]]>>)]
                           /\ cpc' = [cpc EXCEPT ![c] = "watching"]
                      ELSE /\ cpc' = [cpc EXCEPT ![c] = "reply"] /\ UNCHANGED q
           /\ UNCHANGED <<map, made, closed, path, watching, ref, version, view, cs, utook,
                          bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

Reply(c) == /\ cpc[c] = "reply"
            /\ q' = [q EXCEPT ![c] = Append(@, <<"snap", snapv[c]>>)]
            /\ cpc' = [cpc EXCEPT ![c] = "watching"]
            /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, version, view, cs, utook,
                           snapv, bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

(* A leaves: under the lock it leaves subs; the last view out takes the watch (and, *)
(* after the change, closes the session).                                           *)
Leave == /\ cpc["A"] = "watching"
         /\ LET s == cs["A"]
                 left == subs[s] \ {"A"}
            IN /\ subs' = [subs EXCEPT ![s] = left]
               /\ IF left = {}
                  THEN /\ closed' = [closed EXCEPT ![s] = FIXED]
                       /\ utook' = watching[s] /\ watching' = [watching EXCEPT ![s] = NONE]
                       /\ cpc' = [cpc EXCEPT !["A"] = "remove"]
                  ELSE /\ UNCHANGED <<closed, utook, watching>>
                       /\ cpc' = [cpc EXCEPT !["A"] = "gone"]
         /\ UNCHANGED <<map, made, path, ref, version, q, view, cs, snapv,
                        bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

(* Before the change, remove(&t) took whatever the map held. *)
Remove == /\ cpc["A"] = "remove"
          /\ map' = IF ~FIXED \/ map = cs["A"] THEN 0 ELSE map
          /\ cpc' = [cpc EXCEPT !["A"] = "release"]
          /\ UNCHANGED <<made, subs, closed, path, watching, ref, version, q, view, cs, utook,
                         snapv, bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

Release == /\ cpc["A"] = "release"
           /\ ref' = IF utook = NONE THEN ref ELSE [ref EXCEPT ![utook] = @ - 1]
           /\ cpc' = [cpc EXCEPT !["A"] = "gone"]
           /\ UNCHANGED <<map, made, subs, closed, path, watching, version, q, view, cs, utook,
                          snapv, bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

(* main.js: a snapshot replaces the view; an event before any snapshot is dropped, *)
(* and one that doesn't follow the version shown leaves a gap.                     *)
Recv(c) == /\ q[c] # <<>>
           /\ LET m == Head(q[c]) IN
                view' = [view EXCEPT ![c] =
                    IF m[1] = "snap" THEN m[2]
                    ELSE IF @ = NoView THEN NoView
                    ELSE IF @ = m[2] - 1 THEN m[2] ELSE Broken]
           /\ q' = [q EXCEPT ![c] = Tail(@)]
           /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, version, cpc, cs, utook,
                          snapv, bpc, bs, bnp, btook, busy, tpc, ts, tp, sends>>

(* ---- bind: maybe a new transcript; watch its folder; broadcast a snapshot ---- *)

BStart(b) == /\ bpc[b] = "start"
             /\ IF map = 0
                THEN bpc' = [bpc EXCEPT ![b] = "done"] /\ UNCHANGED <<bs, busy>>
                ELSE /\ ~(FIXED /\ busy[map])
                     /\ busy' = IF FIXED THEN [busy EXCEPT ![map] = TRUE] ELSE busy
                     /\ bs' = [bs EXCEPT ![b] = map]
                     /\ bpc' = [bpc EXCEPT ![b] = "reset"]
             /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, version, q, view, cpc, cs,
                            utook, snapv, bnp, btook, tpc, ts, tp, sends>>

BReset(b) == /\ bpc[b] = "reset"
             /\ \E np \in Paths :
                  IF path[bs[b]] = np
                  THEN /\ bpc' = [bpc EXCEPT ![b] = "end"] /\ UNCHANGED <<path, watching, bnp, btook>>
                  ELSE /\ path' = [path EXCEPT ![bs[b]] = np] /\ bnp' = [bnp EXCEPT ![b] = np]
                       /\ btook' = [btook EXCEPT ![b] = watching[bs[b]]]
                       /\ watching' = [watching EXCEPT ![bs[b]] = NONE]
                       /\ bpc' = [bpc EXCEPT ![b] = "release"]
             /\ UNCHANGED <<map, made, subs, closed, ref, version, q, view, cpc, cs, utook, snapv,
                            bs, busy, tpc, ts, tp, sends>>

BRelease(b) == /\ bpc[b] = "release"
               /\ ref' = IF btook[b] = NONE THEN ref ELSE [ref EXCEPT ![btook[b]] = @ - 1]
               /\ bpc' = [bpc EXCEPT ![b] = "acquire"]
               /\ UNCHANGED <<map, made, subs, closed, path, watching, version, q, view, cpc, cs,
                              utook, snapv, bs, bnp, btook, busy, tpc, ts, tp, sends>>

BAcquire(b) == /\ bpc[b] = "acquire"
               /\ ref' = [ref EXCEPT ![bnp[b]] = @ + 1]
               /\ bpc' = [bpc EXCEPT ![b] = "store"]
               /\ UNCHANGED <<map, made, subs, closed, path, watching, version, q, view, cpc, cs,
                              utook, snapv, bs, bnp, btook, busy, tpc, ts, tp, sends>>

(* keep_watch after the change; before it, the watch was stored over whatever was there. *)
Keep(s, p) == IF FIXED /\ (closed[s] \/ watching[s] # NONE \/ path[s] # p)
              THEN /\ ref' = [ref EXCEPT ![p] = @ - 1] /\ UNCHANGED watching
              ELSE /\ watching' = [watching EXCEPT ![s] = p] /\ UNCHANGED ref

BStore(b) == /\ bpc[b] = "store"
             /\ Keep(bs[b], bnp[b])
             /\ bpc' = [bpc EXCEPT ![b] = "end"]
             /\ UNCHANGED <<map, made, subs, closed, path, version, q, view, cpc, cs, utook, snapv,
                            bs, bnp, btook, busy, tpc, ts, tp, sends>>

BEnd(b) == /\ bpc[b] = "end"
           /\ version' = [version EXCEPT ![bs[b]] = @ + 1]
           /\ q' = Send(subs[bs[b]], <<"snap", version[bs[b]] + 1>>)
           /\ busy' = IF FIXED THEN [busy EXCEPT ![bs[b]] = FALSE] ELSE busy
           /\ bpc' = [bpc EXCEPT ![b] = "done"]
           /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, view, cpc, cs, utook, snapv,
                          bs, bnp, btook, tpc, ts, tp, sends>>

(* ---- a screen reader's retry_watch, on the session it was started for ---- *)

TStart == /\ tpc = "start"
          /\ IF map = 0 THEN tpc' = "done" /\ UNCHANGED ts ELSE tpc' = "check" /\ ts' = map
          /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, version, q, view, cpc, cs,
                         utook, snapv, bpc, bs, bnp, btook, busy, tp, sends>>

TCheck == /\ tpc = "check"
          /\ IF watching[ts] # NONE \/ path[ts] = NONE
             THEN tpc' = "done" /\ UNCHANGED tp
             ELSE tpc' = "acquire" /\ tp' = path[ts]
          /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, version, q, view, cpc, cs,
                         utook, snapv, bpc, bs, bnp, btook, busy, ts, sends>>

TAcquire == /\ tpc = "acquire"
            /\ ref' = [ref EXCEPT ![tp] = @ + 1]
            /\ tpc' = "store"
            /\ UNCHANGED <<map, made, subs, closed, path, watching, version, q, view, cpc, cs,
                           utook, snapv, bpc, bs, bnp, btook, busy, ts, tp, sends>>

TStore == /\ tpc = "store"
          /\ Keep(ts, tp)
          /\ tpc' = "done"
          /\ UNCHANGED <<map, made, subs, closed, path, version, q, view, cpc, cs, utook, snapv,
                         bpc, bs, bnp, btook, busy, ts, tp, sends>>

(* ---- pump sends the entries that changed ---- *)

Entries == /\ sends > 0 /\ map # 0
           /\ version' = [version EXCEPT ![map] = @ + 1]
           /\ q' = Send(subs[map], <<"ev", version[map] + 1>>)
           /\ sends' = sends - 1
           /\ UNCHANGED <<map, made, subs, closed, path, watching, ref, view, cpc, cs, utook, snapv,
                          bpc, bs, bnp, btook, busy, tpc, ts, tp>>

Next == \/ \E c \in Clients : Get(c) \/ Push(c) \/ Reply(c) \/ Recv(c)
        \/ Leave \/ Remove \/ Release
        \/ \E b \in Binders : BStart(b) \/ BReset(b) \/ BRelease(b) \/ BAcquire(b) \/ BStore(b) \/ BEnd(b)
        \/ TStart \/ TCheck \/ TAcquire \/ TStore
        \/ Entries

Spec == Init /\ [][Next]_vars

TypeOK == /\ map \in 0..MaxSess /\ \A p \in Paths : ref[p] >= 0

(* Everyone is done: A left, B watches, nothing is in flight or unread. *)
Quiet == /\ cpc["A"] = "gone" /\ cpc["B"] = "watching"
         /\ \A b \in Binders : bpc[b] = "done"
         /\ tpc = "done"
         /\ \A c \in Clients : q[c] = <<>>

(* A view that watches is in the session the terminal's events go to. *)
NoOrphan == Quiet => (map = cs["B"] /\ "B" \in subs[map])

(* Hub.watched counts exactly the folders sessions keep; a session out of the map keeps none. *)
NoLeak == Quiet => /\ \A p \in Paths : ref[p] = Cardinality({s \in 1..made : watching[s] = p})
                   /\ \A s \in 1..made : s # map => watching[s] = NONE

(* The folder watched is the folder of the transcript read. *)
NoStaleWatch == Quiet => (map # 0 => watching[map] \in {NONE, path[map]})

(* The view shows what the session is at. *)
Converges == Quiet => view["B"] = version[cs["B"]]
==========================================================================
