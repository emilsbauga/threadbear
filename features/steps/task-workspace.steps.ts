import { Given, Then, When } from '@cucumber/cucumber';
import { okValue } from '../support/driver.ts';
import type { ThreadbearWorld } from '../support/world.ts';

type Label = { label: string };

Then('the thread has {int} task control(s) named {string}', async function (this: ThreadbearWorld, count: number, name: string) {
  await this.until(`${count} task controls named "${name}"`, async () => {
    const labels = JSON.parse(await this.app.do({ cmd: 'labels' })) as Label[];
    return labels.filter((item) => item.label === name).length === count;
  });
});

Then('the activity bar has no Tasks button', async function (this: ThreadbearWorld) {
  await this.until('the activity bar without Tasks', (d) => {
    const activity = d.rails?.activity ?? [];
    return activity.length > 0 && !activity.some((button) => button.title === 'Tasks');
  });
});

Then('the task {string} is {word} with {int} linked thread(s)', async function (this: ThreadbearWorld, title: string, state: string, count: number) {
  await this.until(`"${title}" saved as ${state} with ${count} threads`, async () => {
    const response = await this.app.do({ cmd: 'mock', method: 'taskByTitle', params: { title } });
    const { task } = JSON.parse(okValue(response)) as { task?: { state: string; threadIds: string[] } };
    return task?.state === state && task.threadIds.length === count;
  });
});

Then('the task {string} appears before {string} in Tasks', async function (this: ThreadbearWorld, first: string, second: string) {
  await this.until(`"${first}" above "${second}" in Tasks`, async () => {
    const labels = JSON.parse(await this.app.do({ cmd: 'labels' })) as Label[];
    const index = (title: string) => labels.findIndex(item => item.label === `Open task ${title}`);
    return index(first) >= 0 && index(first) < index(second);
  });
});

Then('the task {string} was saved as {word} priority in project {string}', async function (this: ThreadbearWorld, title: string, priority: string, projectId: string) {
  await this.until(`"${title}" saved as ${priority} in ${projectId}`, async () => {
    const response = await this.app.do({ cmd: 'mock', method: 'taskByTitle', params: { title } });
    const { task } = JSON.parse(okValue(response)) as { task?: { priority?: string; projectIds?: string[]; projectId?: string } };
    const projects = task?.projectIds ?? (task?.projectId ? [task.projectId] : []);
    return task?.priority === priority && projects.includes(projectId);
  });
});

Then('the project {string} appears before {string} in the Tasks sidebar', async function (this: ThreadbearWorld, first: string, second: string) {
  await this.until('project order in Tasks', async () => {
    const labels = JSON.parse(await this.app.do({ cmd: 'labels' })) as Label[];
    const index = (name: string) => labels.findIndex(item => item.label === `Show ${name} in Tasks`);
    return index(first) >= 0 && index(first) < index(second);
  });
});

// A done card whose follow-ups are the ones given: a "Track: " one is a
// task the agent offers to keep (docs/protocol/task-workspace.md, "Offers on
// the done card").
// An agent's subtask nobody has touched for two weeks sinks into its
// parent's quiet line on the Tasks page.
Given('nobody has touched the task {string} for {int} days', async function (this: ThreadbearWorld, title: string, daysAgo: number) {
  await this.app.do({ cmd: 'mock', method: 'taskTouched', params: { title, daysAgo } });
});

async function finishTurn(world: ThreadbearWorld, threadId: string | undefined, next: string[]) {
  await world.app.do({
    cmd: 'mock',
    method: 'stream',
    params: { threadId, text: 'The imports are tidy.', hz: 120, completed: { needs: 'nothing', next } },
  });
  await world.until('the done turn finished', (now) => now.selection?.status === 'idle' && now.transcript.rows.some((r) => r.kind === 'asks' && r.turn === 'turn_stream'), 20_000);
}

When('the agent there finishes with the follow-ups {string} and {string}', async function (this: ThreadbearWorld, first: string, second: string) {
  const d = await this.app.dump();
  await finishTurn(this, d.selection?.id, [first, second]);
});

// One of the user's tasks, which an agent doesn't close: it waits to close
// when they archive the thread (docs/protocol/task-workspace.md, "Closing
// with the thread").
When('the agent there finishes my task {string}', async function (this: ThreadbearWorld, title: string) {
  const d = await this.app.dump();
  okValue(await this.app.do({ cmd: 'mock', method: 'taskClosing', params: { title, threadId: d.selection?.id } }));
  await finishTurn(this, d.selection?.id, []);
});
