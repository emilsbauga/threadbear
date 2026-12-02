import { createSdkMcpServer } from '@anthropic-ai/claude-agent-sdk';
import type { McpSdkServerConfigWithInstance } from '@anthropic-ai/claude-agent-sdk';
import { buildThreadbearTools, serverInstructions, SERVER_NAME, ALWAYS_ASK_TOOLS, type ThreadControl, type ScheduleControl, type ProjectControl, type AppRestartControl, type RemoteControl } from '../../threadbear-mcp.ts';
import { RUNNER_VERSION } from '../../config.ts';
import type { Coordinators } from '../../coordinators.ts';
import { COORDINATOR_WORKER_PROMPT } from '../../coordinator-policy.ts';
import type { ConnectorService } from '../../connectors.ts';
import type { MemoryToolControl } from '../../memory-vault.ts';
import type { ProjectTaskStore } from '../../project-tasks-store.ts';

export function threadbearMcpServer(control: ThreadControl, selfId: string, schedules?: ScheduleControl, projects?: ProjectControl, appRestarts?: AppRestartControl, bulletReplies: () => boolean = () => true, oneReply: () => boolean = () => false, gateway?: () => string | undefined, gatewayHealth?: () => Promise<ConnectorService[] | undefined>, remote?: () => RemoteControl | undefined, coordinators?: () => Coordinators | undefined, memory?: () => MemoryToolControl | undefined, tasks?: () => ProjectTaskStore | undefined): McpSdkServerConfigWithInstance {
  const one = oneReply();
  const server = createSdkMcpServer({
    name: SERVER_NAME,
    version: RUNNER_VERSION,
    instructions: coordinators?.()?.helperOwner(selfId) ? COORDINATOR_WORKER_PROMPT : serverInstructions(selfId, { one, bulletReplies: bulletReplies(), projects: Boolean(projects) }),
    tools: buildThreadbearTools(control, selfId, Date.now, schedules, projects, appRestarts, { bulletReplies, oneReply: () => one, gateway, gatewayHealth, remote, coordinators, memory, tasks }),
  });
  server.tools = [...ALWAYS_ASK_TOOLS].map((name) => ({ name: name.split('__').at(-1)!, permission_policy: 'always_ask' as const }));
  return server;
}
