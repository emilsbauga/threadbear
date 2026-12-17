# Tasks experiment

With the `taskWorkspace` experiment on, the existing project task store also
serves Tasks. It implies projectTasks. The new fields are optional. A task's
id is stable, its number is a display label scoped to its original project.
A string `projectId` is retained for legacy grouping, with `unfiled` for a
standalone task. `projectIds?: string[]` gives all current memberships when
present (including the primary if still associated). When absent, use
projectId except for unfiled. `tags?: string[]` are labels. Both allow up to
12 entries, tags up to 40 characters. Backlog and Up next are todo tasks
in lists named Backlog and Up next. Saving or commenting never starts work.

- `tasks.list` also returns `workspace: true` when enabled. With no project
  filter it returns each row once. `tasks.updated` continues to replace one
  storage group, keyed by the original projectId.
- `tasks.create` also takes projectIds and tags. Omit projectId to use
  the first projectIds entry or unfiled. `tasks.update` also takes
  projectIds and tags (empty clears), or comment (a nonempty string, up
  to 2,000 characters). A user can removeThread by id to detach a match.
  The last 20 unlinkedThreadIds prevent automatic relinking until the user
  explicitly adds one back. It returns the task as before.
- `tasks.activity` takes taskId or threadId and returns `{items: TaskActivity[]}`
  oldest first. Each item has id, taskId, kind (created, updated or comment),
  body (plain text), by (you, agent or librarian), createdAt (ISO string),
  optional threadId (source thread). A timeline can include changes to
  subtasks. The desktop groups a thread's activity by reply. Historical
  changes keep their original wording and current status comes from tasks.list.
- API 141 adds optional projectIds and tags on projectTasks. Each entry in
  sync:putProjectTasks.tasks can also carry `activity?: TaskActivity[]`.
  Insert activity once alongside accepted changes, never on conflict.
  `sync:taskActivity` takes key, runnerId, taskId or threadId and returns
  `{items: TaskActivity[]}`. Local mode keeps history on disk.
- Phone and web use the signed-in backend directly when a runner has
  opted in, even when it sleeps. Older clients keep their project views.

The first page contains the newest 200 cloud activity records, ordered oldest
first. Pass the response's optional `before` string back for the previous
page. The runner also merges pending changes into the first page by id.
The runner advertises `taskWorkspace: true` from API 141 in its heartbeat.
A sleeping runner retains its last setting. `phone:runners` exposes the flag.
On the signed-in phone and website, `phone:allTasks` reads that runner's
tasks. `phone:createTask` with projectIds saves to Backlog.
`phone:taskActivity` takes runnerId, taskId and optional before.
`phone:commentTask` takes runnerId, taskId and body and writes an activity
without changing the task revision. These calls require the phone token.

## Ready tasks (taskReady experiment, desktop)

With Tasks and Ready tasks on, the local runner can include
`ready: { id, why, inlineThreadId?, expiresAt }` on a task in `tasks.list`
and `tasks.updated`. The id names one suggestion. Only the owner's message
sets inlineThreadId. An agent report surfaces only in Tasks. These are
local display hints. They never change a task's list, revision, links or
state and never go through Convex. Ignore unknown fields and expired hints.
`tasks.update { taskId, dismissReady: id }` dismisses that suggestion alone,
returning the unchanged task. A stale id is refused. A dismissal survives
restarts. Editing the condition can make the task eligible again.

The librarian checks new owner messages and completed turns against open
todo tasks with a condition in their title. A model must confirm that the
condition holds. Plans and work already completed do not qualify. A chat
suggestion and its Tasks entry refer to one match. Opening an existing
thread or preparing a new draft does not send a message.

## Who adds what

The top level of the list is the user's. Agents work underneath it. With
the experiment on, update_tasks checks these rules, and that every task the
call names exists, before writing anything. It refuses the whole call with
a reason when:

- an added task starts done or dropped, or a task added in the call is
  edited to done or dropped in the same call. Finished work goes in the
  reply. The runner's own `tasks.create` is not limited.
- an agent adds a task with no parent, unless `asked` on that task quotes
  (ignoring case, spacing and punctuation, at least 8 characters) something
  the user said in the current turn. A message from a schedule or another
  thread never counts, nor anything in a thread that outside text started
  or reached, nor the brief of a thread the user didn't start. Otherwise
  the agent offers the task in `next`, where Save as task adds it with one
  click. The quote slows an agent down, it doesn't prove what the user
  meant.
- an edit drops a task the same call adds a subtask under.
- an agent adds a subtask without details. Details say in a line why the
  subtask matters to its parent.
- an agent edits a subtask to have no parent.

The librarian adds no questions with the experiment on, though it still
closes open ones that a thread settles, and its stale cleanup skips any
task the user added themselves. An agent's own check-back is a schedule.

## Offers on the done card

An agent offers a top-level task as a `next` row that starts `Track: `
(any case), never in a pick-one set. No new field: an app that doesn't
know the convention shows an ordinary follow-up, and ticking it sends the
row as the user's message, which the agent may then add with `asked`.

With the experiment on, the desktop draws those rows of a local thread
under Tasks on the Done card instead of with the follow-ups. A tick calls
`tasks.create { title, details?, list: "Backlog", projectIds, offer: {
threadId, text } }` at once: no form, no message, and the thread stays
unlinked. `text` is the whole row. The runner keeps the offer beside the
task in tasks.json and returns it as `offer` on that task in `tasks.list`
and `tasks.updated`, a local hint like `ready` that never goes through
Convex. A second `tasks.create` with the same offer answers with that
task and adds nothing. The row then reads Added with the task's number. Other threads'
runners keep their own tasks, so a remote thread's rows stay follow-ups.

While a finished thread has an offer nobody has saved, Quiet inbox keeps
it in the inbox by rule and asks no model ("A task is offered for him to
add."). A scheduled run that brought an archived thread out leaves it out
for the same reason. Archiving the thread without ticking turns the offer
down.

## Closing with the thread

The user's tasks are theirs to close. With the experiment on, an agent's
`update_tasks` edit that sets `done` on a task the user added, or on any
top-level task, leaves its state alone: the rest of the edit goes through,
and the runner notes that the task closes with that thread. The tool's
answer says so, for the agent to pass on. A subtask an agent added closes
at once, as before, and so does anything the user or the librarian closes.

The note is local to the runner, like an offer: kept beside the task in
tasks.json and sent as `closing: { threadId, on }` on that task in
`tasks.list` and `tasks.updated`, never through Convex. The desktop draws
each one on that thread's Done card, under Tasks, as a ticked Close row.
Unticking it calls `tasks.update { taskId, closing: false }` (`true` ticks
it again), which changes only `on`.

When the user archives the thread, the runner sets each ticked task `done`
as theirs, drops the notes, and says which closed in a system note
("Closed with this thread: #2 Release notes page."). An archive by an
agent, a schedule or Quiet inbox closes nothing and leaves them waiting.
Any state set on the task meanwhile, by anyone, settles it instead.

While a ticked task waits on a finished thread, Quiet inbox keeps the
thread in the inbox by rule ("A task of his closes when he archives
this."), a helper thread doesn't archive itself, and a scheduled run
leaves the thread out of the archive.

## Task management by agents

With the experiment enabled, agents can pass a task id to list_tasks for
recent activity, choose project "unfiled", and use projectIds and tags on
add or edit and comment on edit in update_tasks. Edits link the current thread.

The librarian skips unstarted Backlog and Up next tasks in stale cleanup.
Its automatic closures have the librarian as author and include the reason
as a comment. A task removed from its original project is never judged
against that project's later history.

## Follow-up suggestions

An optional idea goes in the Done card's existing `next` list. It has no
task id and doesn't count as open work. On desktop, Save as task opens the
editable capture form. Only Save calls `tasks.create` with list Backlog,
the chosen projectIds and tags. The source thread stays unassigned so its
activity cannot start the saved task. Long suggestions keep their original
text in details. No message is sent.
For an existing task agents link to it and record outcomes in its history.
New subtasks are for milestones and research under a task the user has.
Keep routine steps and current Needs you requests in the thread.
