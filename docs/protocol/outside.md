# Runner protocol: Outside content

## Outside content

Anyone can send Mike an email, so an email's words reaching an agent with
nobody watching are a way in for a stranger (prompt injection). When the
runner starts or wakes a thread's agent on outside content by itself (the
email watcher waking a hibernating thread or passing an email to an open
one: `runner/src/runner/mail.ts`), the message carries `QueuedSend.outside`
(the source, `"email"`), and as its turn starts the thread is marked:
`ThreadSummary.outside: { source, since, savedMode? }` (`savedMode` is set when
the hold caps the thread below Mike's saved `permissionMode`) and `outsideAt`
(both kept on the record, `savedMode` computed for the summary). Until a message
Mike wrote in the thread reaches its agent (from any app, or his pick on a
`show_options` review; not a slash command; queued behind a running turn, it
lifts the hold as it goes in, not when sent; any thread's key writing to it says
`notOwner`, `rpc-gate.ts`, and doesn't count, nor does the runner's own release
follow-up or the Go ahead a plan card sends), or Mike explicitly picks **Full
access** in the app's permission menu (`threads.update({ permissionMode: 'full',
liftOutsideSince?: string })`, never `byAgent`; while an outside-held turn is
active in `starting`, `running`, or `waiting` or outside content is queued, the
runner requires `liftOutsideSince` matching the current `outside.since` and the
desktop app confirms first via an alert dialog before sending it):

- its agent runs on no more than Auto: a Claude thread on Full access is
  put on Auto for its turns, so each action goes past Claude Code's check,
  and a Codex thread runs read-only (`turnPolicy`). The record keeps what
  Mike picked, and lowering the mode from the menu meanwhile is kept for
  after; picking Full access from the menu (without `byAgent`) lifts the
  hold and switches to Full access straight away (subject to
  `checkRaiseOverCeiling`, which checks against the held mode). That pick
  also answers Allow ("Allowed by Full access") on the cards waiting that
  only the hold asked: the hold's own (below) and, on a thread whose own
  pick is Full, a threadbear tool's own card for being below Full
  (`fullAllows`, `onlyHoldAsks`). A card every mode shows (`delete_thread`,
  a plan) still waits, and so does a raise past an Auto or Ask thread's own
  pick (13 Nov 2026: raises never), including one Mike lowered the thread under
  while it waited. An agent's raise (`byAgent`) answers none of them, nor a card whose review finishes after it; a hold card a subagent left after Mike's message lifted the hold is answered only by him. The app's confirm says so while the turn
  waits on a card. Picking any mode from the menu (never an agent's change)
  is told to the agent once with the next message (`modeNews`,
  `modeNewsLine`), so one lifted to Full knows what was blocked may work now.
  The summary's `permissionMode` is what the agent has now, the lower one,
  as are `accessOf` and the ceilings of everything it sends or starts
  (`runner/src/runner/ceiling.ts`), so its words can't reach a Full access
  thread without him.
- a Claude thread's calls to another server's MCP tools that send or post
  (a tool name with send, post, reply, publish, forward, share, invite,
  comment or submit in it, one that makes or changes a calendar event, an
  issue or a pull request, or one that drives another app or a browser: a
  click, typing, a key, navigating) ask him on a card first, even on Auto,
  as a hook's ask comes before Auto's classifier and allow rules
  (`runner/src/adapters/claude/adapter.ts`, `sendsOut` and `onMcpCall`).
  The card reviewer never answers one, and it can't be always allowed.
  Drafts don't ask (`send_draft` does). It's a guess from the tool's name,
  so a shell command that sends (`curl`) is left to Auto's check. A
  subagent's calls ask the same way. The first email on a thread with a
  live CLI gets a fresh CLI on the held mode for its turn (the old one is
  marked to leave, whatever mode it has, as a change from the menu may
  still be on its way to it), so a CLI started on Full never reads it.
- Threadbear's own tools that reach other threads, change what they share
  or open something the agent picked (`send_message`, `create_thread`,
  `schedule_message`, `update_schedule`, `delete_schedule`, `move_thread`,
  `update_thread`, `interrupt_thread`, `delete_thread`, the project tools,
  `update_tasks`, `pin`, `show_options`, `show_panel`, and
  `wait_for_app_restart`, whose text comes back as a turn after the hold
  may have lifted) ask him the same way (`outsideAsks`). One card per call:
  his Allow on that card (not a deny, nor Full access answering it) is kept
  for the call till its result comes (`holdPasses`), and on a thread whose
  own pick is Full the tool's own card for the same call ("Raising access",
  threadbear-mcp.ts), which only the hold made it ask, goes through on it
  with a note saying what it allowed (`takeHoldPass`), used up once. Passes end with the turn, the hold's lift, or a new hold, and come only from an Allow on the Mac (the tool's card is Mac-only). A pass never stands in for a card that shows what the hold's card couldn't (`holdPassable`): one with a shell check to run as Mike (added, or carried to a new folder), a project's brief (`update_project` with a review, a coordinator hand-off, `join_project`), or `move_thread`. Those still ask. On a
  thread he keeps below Full that card still asks, as it asks for more than
  his own pick (the nightly retro, 11 Dec 2026: every held schedule change
  asked twice). Ones that read, or
  reach only this thread or him, don't: `end_turn`, `read_thread`, the
  `list_` tools, `read_project`, `unpin`, `ask_secret`, `add_button`,
  `remember` and `propose_rule`. Its thread key only reads (`GATED_READS`; the
  rest are refused, `rpc-gate.ts`), as a shell command can't hold a card
  open. During a handover that holds on the new runner too, for a thread the
  old one still has: its key works on both, and the new runner reads the hold
  from the old one's summary of the thread. This is the backstop under the passing on below: what reaches
  another thread from it has been past Mike.
- the card reviewer never answers its cards (`reviewsCards`), as it reads
  the same words the agent did. A change it makes is reviewed by Claude
  alone, its review thread held back too, as another lab's CLI wouldn't
  start held back (`reviewLogin`).
- the librarian leaves it until Mike writes (`librarian.ts`, look): what
  it would copy into a project's state, links and questions came from
  someone else's words, and other threads read those.
- `read_thread` of it says so in its head (`held back: …`), so an agent
  reading it weighs its words as someone else's.
- Codex runs MCP tools without asking, even read-only, so a Codex thread is
  never started on outside content by itself: the email watcher keeps an
  email for an open one's next turn, wakes a hibernating one for Mike (a
  note, no turn) with the email kept for his next message, and any other
  message that would start a held-back turn on Codex (a pool moving a held
  thread to a Codex login, outside content passed on from another thread)
  is kept the same way (`outsideOnCodex`, `holdForOwner`), looked at again
  just before the message goes, after every wait (`outsideAtDispatch`), as
  a pool's failover or the account menu can move it meanwhile.
- emails the watcher keeps for a thread's next message (`heldMail`) go to
  its agent with Mike's own message, or into a Claude turn something else
  started (a schedule, another thread, the runner's own), which starts held
  back as they go in; on Codex they wait for his message (`mailMayGo`).
- the hold passes on: a thread a held-back one starts (`create_thread`, its
  schedules) starts held back, on another runner too (the `create` command
  and a runner key's request carry `outside`, the source as the thread asked,
  from backend API 135; an older backend would drop it, so the start is
  refused through one, and a runner from before 10 Dec 2026 ignores it and
  starts the thread free, as before), and its `send_message`, `tb send`,
  `move_thread`'s `then`, reports to the thread that started it, last reply
  to a thread waiting on it (`waitFor`, a review), a topic wake sent to read
  it, a coordinator's briefs to its helpers and the reports of its helpers
  and the threads it started, and the replies of a thread it started on
  another runner (or one an email reaches there since: a reply from a turn
  held back there, by that runner's mirrored notes, `holdOfNote`, read on
  from the last one seen, and held back while unread, or after rows the
  backend let go since the last one read, until Mike's next message there) hold back the
  thread they reach (`outside` on the message,
  kept with a held report, a finished wait, a coordinator's report and a
  far-runner watch). Any message signed with a held-back thread's line
  (`[Sent by the agent in the thread "…" (id8)]`) holds back the thread it
  reaches, whichever way it came. A schedule or reply button a held-back
  thread makes or changes holds back every run or press, even once that
  thread's hold has lifted (`outside` kept in `schedule-authors.json` and on
  the button, never dropped). A schedule made earlier by a thread that is
  held back now holds back its runs too, on the new runner as well while the
  old one has the thread (asked of the old one's summary as each run is
  sent, or of the thread's saved record once that runner has gone and the
  thread isn't taken in yet; never kept from there, as a summary can be
  behind). A draining runner passes it on with
  `threads.create`, `schedules.create`, `schedules.update` and
  `drain.sendScheduled` (`outside`, only ever holding back).
  Its words are never Mike's (`fromMike`), so they don't decline his cards
  or steer into a turn as his would. Moving to another runner goes at the
  held mode, and needs Mike's OK from a thread below Full as before; a
  message that comes queued with a moved thread is never his own here
  (`capMovedCeilings`).
- a `system.note` says so as the mark is made ("An email started this, so
  until you next write here its agent works on Auto and asks you before
  sending anything."), and another as Mike's message or Full access pick lifts
  it (`OUTSIDE_LIFTED` or `OUTSIDE_LIFTED_BY_MODE`), both with `outside: true`,
  so they go to the phone, the website and other Macs, and the desktop never
  folds them into a turn's work.

### The hold's states

The hold is two states on the thread's record, written in three places
(`markOutside`, `liftOutside`, and the Full access pick in `Runner.update`),
with the cards it puts up alongside:

```mermaid
stateDiagram-v2
  direction LR
  state "free" as free
  state "held (outside: source, since)" as held
  [*] --> free
  free --> held: outside content starts a turn, or comes into one (markOutside)
  held --> held: more outside content (since kept, outsideAt moves)
  held --> free: Mike's message reaches the agent (liftOutside)
  held --> free: Mike picks Full access, confirmed if a turn is on (OUTSIDE_LIFTED_BY_MODE)
  note right of held
    a call that sends or reaches other threads asks
    (outsideAsks). Allowed: its own card goes through
    on a Full thread (holdPasses). Lifted by Full:
    the cards only the hold asked are allowed.
    Lifted by a message: waiting cards are declined.
  end note
```

The fixes of late 2026 in this area were to where the hold passes on (other
threads, runners, schedules, a handover), not to these moves, so it stays
plain fields rather than a machine of its own (docs/lifecycles.md).

`outsideAt` stays: what such a thread saves to memory (and every thread it
starts or schedules) is an offer, as for a thread started from outside
(`threadTaint`). The twice-daily "Emails to look at" thread starts on Auto
and held back, and a new list sent into it holds it back again. A thread
the email watcher starts to act on a standing decision keeps its own rule
(it starts on Auto and is tainted by its `startedBy`, but isn't held back,
as the decision is Mike's say-so to act).
