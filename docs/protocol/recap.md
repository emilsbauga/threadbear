# Runner protocol: Recap

## The recap box

The librarian prepares `ThreadSummary.recap` after a turn: a sentence on
the thread's purpose, then the record's `brief` bullets, each starting `- `.
Older recaps have only bullets. The `recapBox` experiment enables the summary
field, mirrored to phone, web and other runners from this fork's API 127.

Every app shows the box above the composer when a recap exists, the thread
is idle and unarchived, `lastActivityAt` is at least 12 hours ago, and the box
wasn't dismissed for that timestamp. Dismissal (×) is per thread and device;
sending a message ends it by advancing `lastActivityAt`.

After 12 hours without a turn, a user message asks the agent to open with the
thread's purpose (`user.message`, above). The runner omits that hint when the
box already showed the purpose, so it isn't repeated.
