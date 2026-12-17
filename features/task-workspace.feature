Feature: Tasks across projects
  Background:
    Given the app is connected to a runner with the demo threads

  @projects.tasks @task-workspace @task-ready
  Scenario: Confirmed work can be dismissed without changing the task
    Then the activity bar's "Tasks" button has the accent dot
    When I click "Tasks" in the activity bar
    Then the activity bar's "Tasks" button has no accent dot
    And the thread has 1 task control named "Open the linked thread for task #8"
    When I press the control "Dismiss this suggestion for task #8"
    Then the thread has 0 task controls named "Open the linked thread for task #8"
    And the task "Verify the watcher after Bruce switches hosts" is todo with 1 linked thread

  @projects.tasks @task-workspace @task-ready
  Scenario: An inline suggestion prepares a draft and does not send it
    When I open the thread "Compare SQLite and plain files for the runner"
    And I press the control "Prepare a draft for task #9"
    Then the composer says "Message the tea room when on the bus"
    And the task "Message the tea room when on the bus" is todo with 0 linked threads

  @projects.tasks @task-workspace
  Scenario: The Tasks rail opens on open work, the task added last first
    When I click "Tasks" in the activity bar
    Then the sidebar shows the "tasks" view
    And the activity bar's "Tasks" button is lit
    And the task "Compare SQLite and plain files" appears before "Relay keys" in Tasks
    And the task "Relay keys" appears before "Pick a sidebar layout for tasks" in Tasks
    And the thread has 0 task controls named "Open task Ship the release notes"
    And the thread has 0 task controls named "Open task Retry with backoff"
    When I press the control "Show Needs you in Tasks"
    Then the thread has 1 task control named "Open task Pick a sidebar layout for tasks"
    And the thread has 0 task controls named "Open task Relay keys"
    When I press the control "Show task columns"
    Then the thread has 1 task control named "Open task Pick a sidebar layout for tasks"
    And the thread has 1 task control named "Show the task list"

  @projects.tasks @task-workspace
  Scenario: Sort, group and widen the list of tasks from the icons beside the add box
    When I click "Tasks" in the activity bar
    And I press the control "Sort tasks"
    And I choose "Oldest added" in the menu
    Then the task "Pick a sidebar layout for tasks" appears before "Relay keys" in Tasks
    When I press the control "Group tasks"
    And I choose "Status" in the menu
    Then the thread has 1 task control named "Hide Backlog tasks"
    And the task "Pick a sidebar layout for tasks" appears before "Make uploads resume after a crash" in Tasks
    When I press the control "Choose which tasks show"
    And I choose "Subtasks as their own rows" in the menu
    Then the thread has 1 task control named "Open task Retry with backoff"
    When I press the control "Group tasks"
    And I choose "No grouping" in the menu
    And I press the control "Sort tasks"
    And I choose "Newest added" in the menu
    Then the thread has 0 task controls named "Open task Ship the release notes"
    When I press the control "Choose which tasks show"
    And I choose "Done and dropped" in the menu
    Then the task "Ship the release notes" appears before "Compare SQLite and plain files" in Tasks

  @projects.tasks @task-workspace
  Scenario: A new task can be saved, planned and drafted without sending anything
    When I click "Tasks" in the activity bar
    And I press the control "New task from anywhere"
    And I type "Try out the new mailbox" where the cursor is
    And I press Return
    Then the thread has 0 task controls named "Choose projects for this task"
    When I press the control "Show No project in Tasks"
    Then the thread has 1 task control named "Open task Try out the new mailbox"
    When I press the control "Open task Try out the new mailbox"
    And I press the control "Move to Up next without starting a thread"
    And I press the control "Show Up next in Tasks"
    Then the thread has 1 task control named "Open task Try out the new mailbox"
    When I press the control "Draft a thread for #1"
    Then the composer says "Try out the new mailbox"
    And the thread has 1 task control named "Remove this task from the draft"
    And the task "Try out the new mailbox" is todo with 0 linked threads
    When I press Return
    Then the task "Try out the new mailbox" is doing with 1 linked thread

  @projects.tasks
  Scenario: Project tasks alone leave the global Tasks rail hidden
    When I open the project "Threadbear"
    Then the project's Tasks say 5 open
    And the activity bar has no Tasks button

  @projects.tasks @task-workspace
  Scenario: A mistaken thread link can be removed
    When I click "Tasks" in the activity bar
    And I press the control "Show Backlog in Tasks"
    And I press the control "Open task Compare SQLite and plain files"
    Then the thread has 1 task control named "Unlink Compare SQLite and plain files for the runner from this task"
    When I press the control "Unlink Compare SQLite and plain files for the runner from this task"
    Then the thread has 0 task controls named "Unlink Compare SQLite and plain files for the runner from this task"
    And the task "Compare SQLite and plain files" is todo with 0 linked threads

  @projects.tasks @task-workspace
  Scenario: One tagged task appears in two projects and once in All tasks
    When I click "Tasks" in the activity bar
    And I press the control "New task from anywhere"
    And I type "Decide on an offline format" where the cursor is
    And I press the control "Choose projects for this task"
    And I press the control "Toggle Threadbear"
    And I press the control "Choose projects for this task"
    And I press the control "Toggle Photo sync"
    And I press the control "Add tags"
    And I type "Offline" where the cursor is
    And I press Return
    And I type "Design" where the cursor is
    And I press Return
    And I press the control "Add tags"
    And I press Return
    Then the task "Decide on an offline format" is todo with 0 linked threads
    When I press the control "Show Threadbear in Tasks"
    Then the thread has 1 task control named "Open task Decide on an offline format"
    When I press the control "Show Photo sync in Tasks"
    Then the thread has 1 task control named "Open task Decide on an offline format"
    When I press the control "Show Offline in Tasks"
    Then the thread has 1 task control named "Open task Decide on an offline format"
    When I press the control "Show All tasks in Tasks"
    Then the thread has 1 task control named "Open task Decide on an offline format"

  @projects.tasks @task-workspace
  Scenario: Order and narrow the list of projects without changing the selected task view
    When I click "Tasks" in the activity bar
    And I press the control "Sort projects in Tasks"
    And I choose "Name" in the menu
    Then the project "Photo sync" appears before "Threadbear" in the Tasks sidebar
    When I press the control "Filter projects in Tasks"
    And I choose "With open tasks" in the menu
    Then the thread has 0 task controls named "Show Photo sync in Tasks"
    And the thread has 1 task control named "Show Threadbear in Tasks"
    When I press the control "Filter projects in Tasks"
    And I choose "All projects" in the menu
    Then the thread has 1 task control named "Show Photo sync in Tasks"

  @projects.tasks @task-workspace
  Scenario: Save a suggested follow-up without sending or starting it
    When I open the thread "Tidy the imports in the uploader"
    And I press the control "Save as task: Turn on the lint rule that sorts imports"
    Then the thread has 1 task control named "Choose projects for this task"
    When I press the control "Save to Backlog without starting a thread"
    Then the thread has 0 task controls named "Choose projects for this task"
    And the card in the composer says "Done"
    And the task "Turn on the lint rule that sorts imports" is todo with 0 linked threads
    When I click "Tasks" in the activity bar
    And I press the control "Show Backlog in Tasks"
    Then the thread has 1 task control named "Open task Turn on the lint rule that sorts imports"

  @projects.tasks @task-workspace
  Scenario: Tick a task the agent offers and it is added without sending anything
    When I open the thread "Tidy the imports in the uploader"
    And the agent there finishes with the follow-ups "Track: Turn on import sorting in CI" and "Rename the helper file"
    Then the card offers the follow-up "[ ] Track: Turn on import sorting in CI"
    And the thread has 0 task controls named "Save as task: Track: Turn on import sorting in CI"
    When I press the control "Add this to your tasks, in Backlog"
    Then the card offers the follow-up "[x] Track: Turn on import sorting in CI (added #"
    And the card in the composer says "Done"
    And the task "Turn on import sorting in CI" is todo with 0 linked threads
    And the thread has 1 task control named "Save as task: Rename the helper file"

  @projects.tasks @task-workspace
  Scenario: A task of mine the agent finished closes when I archive the thread
    When I open the thread "Tidy the imports in the uploader"
    And the agent there finishes my task "Relay keys"
    Then the card offers the follow-up "[x] Close #5 Relay keys"
    When I press the control "Closes when you archive this thread. Untick to keep it open"
    Then the card offers the follow-up "[ ] Close #5 Relay keys"
    And the card in the composer says "Done"
    When I press the control "Stays open. Tick to close it when you archive this thread"
    Then the card offers the follow-up "[x] Close #5 Relay keys"
    And the task "Relay keys" is waiting with 0 linked threads
    When I archive the open thread
    Then the task "Relay keys" is done with 0 linked threads

  @projects.tasks @task-workspace
  Scenario: Unfold a task in place, with its quiet subtasks sunk into one line
    Given nobody has touched the task "Retry with backoff" for 20 days
    When I click "Tasks" in the activity bar
    Then the thread has 1 task control named "Show subtasks of Make uploads resume after a crash"
    And the thread has 0 task controls named "Open task Resume from the last good chunk"
    When I press the control "Show subtasks of Make uploads resume after a crash"
    Then the thread has 1 task control named "Open task Resume from the last good chunk"
    And the thread has 0 task controls named "Open task Retry with backoff"
    When I press the control "Show 1 quiet subtask of Make uploads resume after a crash"
    Then the thread has 1 task control named "Open task Retry with backoff"
    When I press the control "Hide subtasks of Make uploads resume after a crash"
    Then the thread has 0 task controls named "Open task Resume from the last good chunk"
    And the thread has 0 task controls named "Open task Retry with backoff"

  @projects.tasks @task-workspace
  Scenario: Return on an empty title keeps New task open for typing
    When I click "Tasks" in the activity bar
    And I press the control "New task from anywhere"
    And I press Return
    Then the thread has 1 task control named "Choose projects for this task"
    When I type "Check the saved draft" where the cursor is
    And I press the control "Choose projects for this task"
    And I press the control "Toggle Threadbear"
    And I press Return
    Then the task "Check the saved draft" is todo with 0 linked threads
    And the thread has 0 task controls named "Choose projects for this task"

  @projects.tasks @task-workspace
  Scenario: New task takes a priority and suggests a project from the title's words
    When I click "Tasks" in the activity bar
    And I press the control "New task from anywhere"
    And I type "Resume uploads on flaky wifi" where the cursor is
    Then the thread has 1 task control named "Clear the suggested project"
    When I press the control "Set priority"
    And I press the control "Set priority to Urgent"
    And I press Return
    Then the task "Resume uploads on flaky wifi" was saved as urgent priority in project "p_3b1d9e20"
