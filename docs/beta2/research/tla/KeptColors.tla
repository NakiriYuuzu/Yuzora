--------------------------- MODULE KeptColors ---------------------------
(***************************************************************************)
(* yuzora-shell: Space badge colors kept in Herdr's shared state           *)
(* ("yuzora.space.colors"). Three mods (status bar, tab bar, pane header)   *)
(* each call spaceBadges(their list, shared(COLORS)) and write the result  *)
(* back with setShared when it changed: a read-modify-write of one map.    *)
(* badges::assign keeps a color once given and gives a new Space the        *)
(* palette's least used color (the first of ties).                        *)
(*                                                                         *)
(* Atomic: whether a caller's read and write are one step. In the app they *)
(* are: shared() and setShared() are synchronous calls into one main-thread *)
(* store (app/src/mods.rs), and badgesOf() never yields between them.       *)
(*                                                                         *)
(* Checked: a color, once kept or shown for a Space, never changes.         *)
(* Model: MCKeptColors.tla with MCKeptColors.cfg (Atomic = TRUE, passes);   *)
(* MCKeptColors_split.cfg (Atomic = FALSE) fails ShownIsKept, run by hand.  *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Spaces, Palette, Lists, None, Atomic

Callers == DOMAIN Lists

VARIABLES kept, snap, shown, live, ever

vars == <<kept, snap, shown, live, ever>>

Uses(k, c) == Cardinality({s \in Spaces : k[s] = c})

\* badges::assign's choice: the least used color, the first of ties.
Least(k) == Palette[CHOOSE i \in 1..Len(Palette) :
                \A j \in 1..Len(Palette) :
                    \/ Uses(k, Palette[i]) < Uses(k, Palette[j])
                    \/ (Uses(k, Palette[i]) = Uses(k, Palette[j]) /\ i <= j)]

\* badges::badges over one caller's list, in its order.
RECURSIVE Assign(_, _)
Assign(k, l) == IF l = <<>> THEN k
                ELSE LET s == Head(l)
                         k2 == IF k[s] = None THEN [k EXCEPT ![s] = Least(k)] ELSE k
                     IN Assign(k2, Tail(l))

Init == /\ kept = [s \in Spaces |-> None]
        /\ snap = [c \in Callers |-> None]
        /\ shown = [s \in Spaces |-> None]
        /\ live = {}
        /\ ever = {}

\* Each caller lists the Spaces there are now, in its own order.
Listed(c) == SelectSeq(Lists[c], LAMBDA s : s \in live)

\* A Space is made (a new id), or closed (its color stays kept).
Make(s) == /\ s \notin ever
           /\ live' = live \cup {s}
           /\ ever' = ever \cup {s}
           /\ UNCHANGED <<kept, snap, shown>>

Close(s) == /\ s \in live
            /\ live' = live \ {s}
            /\ UNCHANGED <<kept, snap, shown, ever>>

Show(k, l) == [s \in Spaces |-> IF \E i \in 1..Len(l) : l[i] = s THEN k[s] ELSE shown[s]]

\* One render: read, compute, show, write back.
Render(c) == /\ Atomic
             /\ LET k == Assign(kept, Listed(c)) IN
                /\ kept' = k
                /\ shown' = Show(k, Listed(c))
             /\ UNCHANGED <<snap, live, ever>>

\* The same, split in two steps: another caller can run in between.
Read(c) == /\ ~Atomic
           /\ snap[c] = None
           /\ snap' = [snap EXCEPT ![c] = kept]
           /\ UNCHANGED <<kept, shown, live, ever>>

Write(c) == /\ ~Atomic
            /\ snap[c] # None
            /\ LET k == Assign(snap[c], Listed(c)) IN
               /\ kept' = k
               /\ shown' = Show(k, Listed(c))
            /\ snap' = [snap EXCEPT ![c] = None]
            /\ UNCHANGED <<live, ever>>

Next == \/ \E c \in Callers : Render(c) \/ Read(c) \/ Write(c)
        \/ \E s \in Spaces : Make(s) \/ Close(s)

Spec == Init /\ [][Next]_vars

TypeOK == /\ kept \in [Spaces -> {Palette[i] : i \in 1..Len(Palette)} \cup {None}]

\* A kept color never changes, and a color shown is the one kept.
Stable == [][\A s \in Spaces : kept[s] # None => kept'[s] = kept[s]]_vars
ShownStays == [][\A s \in Spaces : shown[s] # None => shown'[s] = shown[s]]_vars
ShownIsKept == \A s \in Spaces : shown[s] # None => shown[s] = kept[s]
=============================================================================
