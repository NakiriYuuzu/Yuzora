---------------------------- MODULE Tick ----------------------------
(***************************************************************************)
(* The screen reader of one session in hub.rs: kick() starts a tick thread  *)
(* when the session is reading() and looking(); tick() reads the screen     *)
(* until it is not. Each step below is one critical section of the Session  *)
(* mutex (or one step outside it), so TLC tries every interleaving.         *)
(*                                                                          *)
(*   active  - reading() without glance: working, blocked, a panel, expect  *)
(*   glance  - "read the screen once": a view opened or the binding reset   *)
(*   visible - looking(): a view of the session is on screen                *)
(*   pend    - threads that changed the state and are about to call kick()  *)
(*                                                                          *)
(* Run:  tlc -deadlock -config Tick.cfg Tick.tla        (after: all hold)  *)
(*       tlc -deadlock -config TickBefore.cfg Tick.tla  (before: broken)   *)
(*                                                                          *)
(* The two changes, each a constant: FALSE is the code before it.           *)
(*   RebindKicks      - bind() calls kick() after it sets glance            *)
(*   GlanceTakenFirst - tick() clears glance when it decides not to wait,   *)
(*                      not after the read                                  *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS RebindKicks, GlanceTakenFirst, MaxEnv

Threads == {1, 2}

VARIABLES active, glance, visible, ticking, pc, pend, budget,
          owed,   \* a glance request no read attempt has started after yet
          fresh,  \* a glance request came since the last zero-wait iteration
          hot     \* two zero-wait iterations with no request between them

vars == <<active, glance, visible, ticking, pc, pend, budget, owed, fresh, hot>>

Reading == active \/ glance
Alive == {t \in Threads : pc[t] # "none"}

Init == /\ active = FALSE /\ glance = FALSE /\ visible = FALSE
        /\ ticking = FALSE /\ pc = [t \in Threads |-> "none"]
        /\ pend = 0 /\ budget = MaxEnv
        /\ owed = FALSE /\ fresh = FALSE /\ hot = FALSE

Env(next) == budget > 0 /\ budget' = budget - 1 /\ next

(* set_status, pump, expect_turn: the change, then kick(). *)
BecomeActive == Env(active' = TRUE /\ pend' = pend + 1
                    /\ UNCHANGED <<glance, visible, ticking, pc, owed, fresh, hot>>)

(* A signal or expect runs out, or the program says it is idle: nobody kicks. *)
BecomeIdle == Env(active' = FALSE
                  /\ UNCHANGED <<glance, visible, ticking, pc, pend, owed, fresh, hot>>)

(* watch, set_visible(true): visible, glance, then kick(). *)
Show == Env(visible' = TRUE /\ glance' = TRUE /\ owed' = TRUE /\ fresh' = TRUE
            /\ pend' = pend + 1 /\ UNCHANGED <<active, ticking, pc, hot>>)

(* set_visible(false), unwatch: nobody kicks; a hidden view is owed nothing. *)
Hide == Env(visible' = FALSE /\ owed' = FALSE
            /\ UNCHANGED <<active, glance, ticking, pc, pend, fresh, hot>>)

(* bind() resets the session (a new agent or transcript) and sets glance. Before
   the change only pump() kicked, and only when the transcript had lines. *)
Rebind == Env(/\ glance' = TRUE /\ owed' = TRUE /\ fresh' = TRUE
              /\ \/ pend' = pend + 1
                 \/ ~RebindKicks /\ pend' = pend
              /\ UNCHANGED <<active, visible, ticking, pc, hot>>)

Kick == /\ pend > 0
        /\ pend' = pend - 1
        /\ IF ticking \/ ~Reading \/ ~visible
           THEN UNCHANGED <<ticking, pc>>
           ELSE /\ ticking' = TRUE
                /\ \E t \in Threads \ Alive : pc' = [pc EXCEPT ![t] = "check"]
        /\ UNCHANGED <<active, glance, visible, budget, owed, fresh, hot>>

(* The top of tick()'s loop, under the lock. *)
Check(t) == /\ pc[t] = "check"
            /\ IF ~(Reading /\ visible)
               THEN /\ ticking' = FALSE /\ pc' = [pc EXCEPT ![t] = "none"]
                    /\ UNCHANGED <<glance, fresh, hot>>
               ELSE /\ pc' = [pc EXCEPT ![t] = "sleep"]
                    /\ UNCHANGED ticking
                    /\ IF glance
                       THEN /\ hot' = (hot \/ ~fresh) /\ fresh' = FALSE
                            /\ glance' = IF GlanceTakenFirst THEN FALSE ELSE glance
                       ELSE UNCHANGED <<glance, fresh, hot>>
            /\ UNCHANGED <<active, visible, pend, budget, owed>>

(* After the sleep (and retry_watch, pump): terminal.read goes out. It covers every *)
(* request made before it, none made while it is out.                             *)
Read(t) == /\ pc[t] = "sleep"
           /\ pc' = [pc EXCEPT ![t] = "read"]
           /\ owed' = FALSE
           /\ UNCHANGED <<active, glance, visible, ticking, pend, budget, fresh, hot>>

(* It answers (before the change, glance is cleared then), or fails: continue. *)
ReadOk(t) == /\ pc[t] = "read"
             /\ pc' = [pc EXCEPT ![t] = "check"]
             /\ glance' = IF GlanceTakenFirst THEN glance ELSE FALSE
             /\ UNCHANGED <<active, visible, ticking, pend, budget, owed, fresh, hot>>

ReadFails(t) == /\ pc[t] = "read"
                /\ pc' = [pc EXCEPT ![t] = "check"]
                /\ UNCHANGED <<active, glance, visible, ticking, pend, budget, owed, fresh, hot>>

Tick(t) == Check(t) \/ Read(t) \/ ReadOk(t) \/ ReadFails(t)

Next == BecomeActive \/ BecomeIdle \/ Show \/ Hide \/ Rebind \/ Kick
        \/ \E t \in Threads : Tick(t)

Spec == Init /\ [][Next]_vars /\ WF_vars(Kick) /\ \A t \in Threads : WF_vars(Tick(t))

TypeOK == /\ pc \in [Threads -> {"none", "check", "sleep", "read"}]
          /\ pend \in 0..MaxEnv /\ budget \in 0..MaxEnv

(* Safety. *)
AtMostOneTick == Cardinality(Alive) <= 1
TickingIsAThread == ticking = (Alive # {})
(* Nothing is left that should be read with no thread to read it and none to start one. *)
NoLostWakeup == (pend = 0 /\ ~ticking) => ~(Reading /\ visible)
(* A view that asked for a look gets a read started after it asked. *)
GlanceServed == (pend = 0 /\ ~ticking /\ visible) => ~owed
(* No busy loop: an iteration that doesn't wait answers a request of its own. *)
NoHotLoop == ~hot

(* Liveness: once nothing is to be read, the thread stops. *)
Stops == [](~(Reading /\ visible) => <>(~ticking \/ (Reading /\ visible)))
==========================================================================
