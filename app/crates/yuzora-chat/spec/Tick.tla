---------------------------- MODULE Tick ----------------------------
(***************************************************************************)
(* The screen reader of one session in hub.rs: kick() starts a tick thread  *)
(* when the session is reading() and looking(); tick() reads the screen     *)
(* until it is not. Each step below is one critical section of the Session  *)
(* mutex (or one step outside it), so TLC tries every interleaving.         *)
(*                                                                          *)
(*   there   - reading(): an agent runs in the terminal; end() clears it    *)
(*   active  - busy() without glance: working, blocked, a panel, expect     *)
(*   glance  - "read the screen once": a view opened or the binding reset   *)
(*   visible - looking(): a view of the session is on screen                *)
(*   look    - keys went in from the chat: read soon, and often (hurry)     *)
(*   driving - the menu lock is written, by a switch or a slash command:    *)
(*             reads are skipped, and one it began during is thrown away    *)
(*   unseen  - the person opened a menu in the terminal, which nobody tells *)
(*   pend    - threads that changed the state and are about to call kick()  *)
(*                                                                          *)
(* Run:  tlc -deadlock -config Tick.cfg Tick.tla        (after: all hold)  *)
(*       tlc -deadlock -config TickBefore.cfg Tick.tla  (before: broken)   *)
(*                                                                          *)
(* The changes, each a constant: FALSE is the code before it.               *)
(*   RebindKicks      - bind() calls kick() after it sets glance            *)
(*   GlanceTakenFirst - tick() clears glance when it decides not to wait,   *)
(*                      not after the read                                  *)
(*   KickWakes        - kick() ends the wait of a thread there is, which    *)
(*                      slept its time out                                  *)
(*   IdleLook         - a screen on view is read now and then also while    *)
(*                      nothing is busy, for as long as an agent is there.  *)
(*                      Without it nobody saw a menu opened by hand, and a  *)
(*                      command, which ends with a look and no glance, was  *)
(*                      read only if that look didn't run out first.        *)
(*   ReadsFree        - a read of the screen that is out holds no lock: keys  *)
(*                      go in meanwhile, and what it read then doesn't count. *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS RebindKicks, GlanceTakenFirst, KickWakes, IdleLook, ReadsFree, MaxEnv

Threads == {1, 2}

VARIABLES there, unseen, active, glance, visible, look, driving, ticking, pc, pend, budget,
          owed,   \* a glance request no read attempt has started after yet
          fresh,  \* a glance request came since the last zero-wait iteration
          hot,    \* two zero-wait iterations with no request between them
          taken   \* the menu lock was written since the read that is out began

vars == <<there, unseen, active, glance, visible, look, driving, ticking, pc, pend, budget, owed, fresh, hot, taken>>

Busy == active \/ glance \/ look
Reading == there /\ (Busy \/ IdleLook)
Waiting == {"quick", "slow", "idle"}
Alive == {t \in Threads : pc[t] # "none"}

Init == /\ there = TRUE /\ unseen = FALSE
        /\ active = FALSE /\ glance = FALSE /\ visible = FALSE
        /\ look = FALSE /\ driving = FALSE
        /\ ticking = FALSE /\ pc = [t \in Threads |-> "none"]
        /\ pend = 0 /\ budget = MaxEnv
        /\ owed = FALSE /\ fresh = FALSE /\ hot = FALSE /\ taken = FALSE

Env(next) == budget > 0 /\ budget' = budget - 1 /\ next

(* set_status, pump, expect_turn: the change, then kick(). *)
BecomeActive == Env(/\ there /\ active' = TRUE /\ pend' = pend + 1
                    /\ UNCHANGED <<there, unseen, glance, visible, look, driving, ticking, pc, owed, fresh, hot>>)

(* A signal or expect runs out, or the program says it is idle: nobody kicks. *)
BecomeIdle == Env(/\ active' = FALSE
                  /\ UNCHANGED <<there, unseen, glance, visible, look, driving, ticking, pc, pend, owed, fresh, hot>>)

(* A menu opened in the terminal itself: herdr-core tells nobody. *)
ByHand == Env(/\ there /\ unseen' = TRUE
              /\ UNCHANGED <<there, active, glance, visible, look, driving, ticking, pc, pend, owed, fresh, hot>>)

(* look(): just before the keys go out, then kick(). It runs out by itself. *)
Look == Env(/\ there /\ look' = TRUE /\ pend' = pend + 1
            /\ UNCHANGED <<there, unseen, active, glance, visible, driving, ticking, pc, owed, fresh, hot>>)
LookOver == Env(/\ look' = FALSE
                /\ UNCHANGED <<there, unseen, active, glance, visible, driving, ticking, pc, pend, owed, fresh, hot>>)

(* The menu lock: written by switch.rs. A read of the screen that is out held it before the change. *)
Drive == Env(/\ ~driving /\ (ReadsFree \/ \A t \in Threads : pc[t] # "read")
             /\ driving' = TRUE /\ taken' = TRUE
             /\ UNCHANGED <<there, unseen, active, glance, visible, look, ticking, pc, pend, owed, fresh, hot>>)
(* switched(): glance, then kick(). *)
DriveOver == /\ driving /\ driving' = FALSE
             /\ glance' = TRUE /\ owed' = (visible /\ there) /\ fresh' = TRUE /\ pend' = pend + 1
             /\ UNCHANGED <<there, unseen, active, visible, look, ticking, pc, budget, hot>>
(* command(): what it opened is on the screen, and it ends with a look only. *)
CommandOver == /\ driving /\ driving' = FALSE
               /\ look' = TRUE /\ owed' = (visible /\ there) /\ pend' = pend + 1
               /\ UNCHANGED <<there, unseen, active, glance, visible, ticking, pc, budget, fresh, hot>>

(* watch, set_visible(true): visible, glance, then kick(). *)
Show == Env(/\ visible' = TRUE /\ glance' = TRUE /\ owed' = there /\ fresh' = TRUE
            /\ pend' = pend + 1 /\ UNCHANGED <<there, unseen, active, look, driving, ticking, pc, hot>>)

(* set_visible(false), unwatch: nobody kicks; a hidden view is owed nothing. *)
Hide == Env(/\ visible' = FALSE /\ owed' = FALSE
            /\ UNCHANGED <<there, unseen, active, glance, look, driving, ticking, pc, pend, fresh, hot>>)

(* bind() resets the session (a new agent or transcript, or one that is back) and sets
   glance. Before the change only pump() kicked, and only when the transcript had lines. *)
Rebind == Env(/\ there' = TRUE /\ glance' = TRUE /\ owed' = TRUE /\ fresh' = TRUE
              /\ \/ pend' = pend + 1
                 \/ ~RebindKicks /\ pend' = pend
              /\ UNCHANGED <<unseen, active, visible, look, driving, ticking, pc, hot>>)

(* end(): the agent left. Nobody kicks: a thread there is finds out when its wait ends. *)
End == Env(/\ there' = FALSE /\ unseen' = FALSE /\ active' = FALSE /\ look' = FALSE
           /\ glance' = FALSE /\ owed' = FALSE
           /\ UNCHANGED <<visible, driving, ticking, pc, pend, fresh, hot>>)

Kick == /\ pend > 0
        /\ pend' = pend - 1
        /\ IF ticking
           THEN /\ UNCHANGED ticking
                /\ pc' = [t \in Threads |-> IF KickWakes /\ pc[t] \in Waiting THEN "check" ELSE pc[t]]
           ELSE IF ~Reading \/ ~visible
           THEN UNCHANGED <<ticking, pc>>
           ELSE /\ ticking' = TRUE
                /\ \E t \in Threads \ Alive : pc' = [pc EXCEPT ![t] = "check"]
        /\ UNCHANGED <<there, unseen, active, glance, visible, look, driving, budget, owed, fresh, hot>>

(* The top of tick()'s loop, under the lock, when it begins and when a wait ends: the  *)
(* next read may be due or not. A wait is short while keys may still have an effect,   *)
(* and long while nothing is busy.                                                     *)
Check(t) == /\ pc[t] \in {"check"} \cup Waiting
            /\ IF ~(Reading /\ visible)
               THEN /\ ticking' = FALSE /\ pc' = [pc EXCEPT ![t] = "none"]
                    /\ UNCHANGED <<glance, fresh, hot>>
               ELSE /\ UNCHANGED ticking
                    /\ IF glance
                       THEN /\ hot' = (hot \/ ~fresh) /\ fresh' = FALSE
                            /\ glance' = IF GlanceTakenFirst THEN FALSE ELSE glance
                            /\ pc' = [pc EXCEPT ![t] = "go"]
                       ELSE /\ \E next \in {"go", IF look THEN "quick" ELSE IF active THEN "slow" ELSE "idle"} :
                                 pc' = [pc EXCEPT ![t] = next]
                            /\ UNCHANGED <<glance, fresh, hot>>
            /\ UNCHANGED <<there, unseen, active, visible, look, driving, pend, budget, owed>>

(* After retry_watch and pump: terminal.read goes out, unless the menu lock is written.  *)
(* It covers every request made before it, none made while it is out.                    *)
Read(t) == /\ pc[t] = "go"
           /\ IF driving
              THEN pc' = [pc EXCEPT ![t] = "check"] /\ UNCHANGED <<owed, unseen>>
              ELSE pc' = [pc EXCEPT ![t] = "read"] /\ owed' = FALSE /\ unseen' = FALSE
           /\ taken' = FALSE
           /\ UNCHANGED <<there, active, glance, visible, look, driving, ticking, pend, budget, fresh, hot>>

(* It answers (before the change, glance is cleared then), or fails: continue. *)
ReadOk(t) == /\ pc[t] = "read"
             /\ pc' = [pc EXCEPT ![t] = "check"]
             /\ glance' = IF GlanceTakenFirst THEN glance ELSE FALSE
             (* Thrown away it covers nothing. *)
             /\ owed' = (owed \/ (taken /\ visible /\ there))
             /\ unseen' = (unseen \/ (taken /\ there))
             /\ UNCHANGED <<there, active, visible, look, driving, ticking, pend, budget, fresh, hot, taken>>

ReadFails(t) == /\ pc[t] = "read"
                /\ pc' = [pc EXCEPT ![t] = "check"]
                /\ UNCHANGED <<there, unseen, active, glance, visible, look, driving, ticking, pend, budget, owed, fresh, hot>>

Tick(t) == ((Check(t) \/ ReadFails(t)) /\ UNCHANGED taken) \/ Read(t) \/ ReadOk(t)

Next == \/ UNCHANGED taken /\ (\/ BecomeActive \/ BecomeIdle \/ ByHand \/ Show \/ Hide \/ Rebind \/ End
                               \/ Look \/ LookOver \/ DriveOver \/ CommandOver \/ Kick)
        \/ Drive
        \/ \E t \in Threads : Tick(t)

Spec == Init /\ [][Next]_vars /\ WF_vars(Kick /\ UNCHANGED taken) /\ \A t \in Threads : WF_vars(Tick(t))

TypeOK == /\ pc \in [Threads -> {"none", "check", "go", "read"} \cup Waiting]
          /\ pend \in 0..2 * MaxEnv /\ budget \in 0..MaxEnv

(* Safety. *)
AtMostOneTick == Cardinality(Alive) <= 1
TickingIsAThread == ticking = (Alive # {})
(* Nothing is left that should be read with no thread to read it and none to start one. *)
NoLostWakeup == (pend = 0 /\ ~ticking) => ~(Reading /\ visible)
(* A view that asked for a look gets a read started after it asked. *)
GlanceServed == (pend = 0 /\ ~ticking /\ ~driving /\ visible) => ~owed
(* Keys from the chat never wait out a slow wait: their effect is read soon. *)
KeysAreQuick == (pend = 0 /\ look) => \A t \in Threads : pc[t] \notin {"slow", "idle"}
(* No busy loop: an iteration that doesn't wait answers a request of its own. *)
NoHotLoop == ~hot

(* Liveness: once nothing is to be read, the thread stops. *)
Stops == [](~(Reading /\ visible) => <>(~ticking \/ (Reading /\ visible)))
(* What is opened in the terminal itself is read, while a view shows it. *)
ByHandIsSeen == (unseen /\ visible) ~> (~unseen \/ ~visible \/ driving)
==========================================================================
