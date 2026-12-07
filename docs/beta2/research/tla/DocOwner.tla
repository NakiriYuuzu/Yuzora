---------------------------- MODULE DocOwner ----------------------------
(***************************************************************************)
(* yuzora-files: one pane at a time draws a document's editor (its owner); *)
(* the same EditorState entity is never drawn twice in one frame.          *)
(*                                                                         *)
(* The code (app/crates/yuzora-files/src/docs.rs):                         *)
(*   Draw  = editor_component: an unowned document is claimed by the pane  *)
(*           drawing it; the pane draws the editor iff it is the owner,    *)
(*           else the "elsewhere" placeholder.                             *)
(*   Claim = elsewhere()'s on_click: the pane takes the document over.     *)
(*   Close = release(id, Some(owner)) from doc-pane.js close(): the pane's *)
(*           claim goes with it.                                           *)
(* Each pane copy has its own owner string (doc-pane.js: kind + random), so*)
(* a pane is its owner here. A frame draws each open pane at most once, in *)
(* any order; panes may skip a frame (hidden, or showing the preview).     *)
(*                                                                         *)
(* CloseInFrame: whether a pane can let go while a frame is being drawn.   *)
(* In the app it can't (close handlers and clicks run between frames on    *)
(* the main thread); TRUE shows that this is what the rule rests on.       *)
(* DocOwner.cfg (FALSE) passes; DocOwner_close_in_frame.cfg (TRUE) fails    *)
(* OneDrawer, run by hand: tlc -config DocOwner_close_in_frame.cfg DocOwner  *)
(***************************************************************************)
EXTENDS FiniteSets, Naturals

CONSTANTS Panes, None, CloseInFrame

VARIABLES owner, open, phase, rendered, drawn

vars == <<owner, open, phase, rendered, drawn>>

TypeOK == /\ owner \in Panes \cup {None}
          /\ open \subseteq Panes
          /\ phase \in {"idle", "drawing"}
          /\ rendered \subseteq Panes
          /\ drawn \subseteq rendered

Init == /\ owner = None
        /\ open = Panes
        /\ phase = "idle"
        /\ rendered = {}
        /\ drawn = {}

StartFrame == /\ phase = "idle"
              /\ phase' = "drawing"
              /\ rendered' = {}
              /\ drawn' = {}
              /\ UNCHANGED <<owner, open>>

Draw(p) == /\ phase = "drawing"
           /\ p \in open \ rendered
           /\ owner' = IF owner = None THEN p ELSE owner
           /\ rendered' = rendered \cup {p}
           /\ drawn' = IF owner' = p THEN drawn \cup {p} ELSE drawn
           /\ UNCHANGED <<open, phase>>

EndFrame == /\ phase = "drawing"
            /\ phase' = "idle"
            /\ UNCHANGED <<owner, open, rendered, drawn>>

Claim(p) == /\ phase = "idle"
            /\ p \in open
            /\ owner # p
            /\ owner' = p
            /\ UNCHANGED <<open, phase, rendered, drawn>>

Close(p) == /\ phase = "idle" \/ CloseInFrame
            /\ p \in open
            /\ open' = open \ {p}
            /\ owner' = IF owner = p THEN None ELSE owner
            /\ UNCHANGED <<phase, rendered, drawn>>

\* A pane opened again is a new pane copy: a new owner string, no claim yet.
Reopen(p) == /\ phase = "idle"
             /\ p \notin open
             /\ open' = open \cup {p}
             /\ UNCHANGED <<owner, phase, rendered, drawn>>

Next == \/ StartFrame
        \/ EndFrame
        \/ \E p \in Panes : Draw(p) \/ Claim(p) \/ Close(p) \/ Reopen(p)

Spec == Init /\ [][Next]_vars

\* The rule: at most one pane draws the editor in a frame.
OneDrawer == Cardinality(drawn) <= 1

\* A closed pane holds no claim: the next pane to draw the document gets it.
OwnerIsOpen == owner = None \/ owner \in open

\* Once a pane has drawn in a frame, the document has an owner.
ClaimedWhenDrawn == (phase = "drawing" /\ rendered # {}) => owner # None
=============================================================================
